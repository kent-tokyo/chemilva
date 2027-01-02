//! What would settle a result that the stated concentration ranges leave open.
//!
//! A `straddles` verdict says the ranges reach different results. This module
//! answers the next question: which ingredient's concentration decides it, and
//! at which concentration the result changes. It uses nothing but the engine
//! itself: one ingredient's range is replaced by a narrower one, the endpoint is
//! classified again, and the verdict is compared. No rule is repeated here, so
//! the answer cannot drift from the classification.
use crate::RuleBook;
use crate::model::*;
use chemilva_core::Percent;

/// Evaluations of the engine spent on one ingredient. Boundaries take about
/// forty each; when the budget ends, what is left is reported as not searched.
const BUDGET: usize = 300;
/// Evaluations spent on groups of ingredients, for one endpoint.
const SET_BUDGET: usize = 4000;
/// Largest group searched.
const MAX_SET: usize = 3;
/// Evaluations spent trying to prove one group before it is only sampled.
const PROOF_BUDGET: usize = 120;

/// The result of an endpoint for narrowed ranges.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Seen {
    /// Decided: the category, or `None` for "not classified".
    Decided(Option<String>),
    Held(Reason, Option<String>, Option<String>),
    /// No composition with these ranges exists (the sum cannot be 100 %).
    Impossible,
}

fn seen(m: &Mixture, book: RuleBook, endpoint: &str) -> Seen {
    if crate::engine::validate(m).is_err() {
        return Seen::Impossible;
    }
    match crate::engine::classify_endpoint(m, book, endpoint) {
        Ok(Some(o)) => match o.verdict {
            Verdict::Classified { category } => Seen::Decided(Some(category)),
            Verdict::NotClassified => Seen::Decided(None),
            Verdict::Undetermined {
                reason,
                at_lower,
                at_upper,
                ..
            } => Seen::Held(reason, at_lower, at_upper),
        },
        // The engine gives no outcome: nothing to decide from.
        _ => Seen::Held(Reason::UnsupportedInput, None, None),
    }
}

/// The mixture with narrower ranges, given to `use_it` and then put back, so
/// that the thousands of trials of one search share one copy.
fn narrowed<T>(
    work: &mut Mixture,
    ranges: &[(usize, u64, u64)],
    use_it: impl FnOnce(&Mixture) -> T,
) -> T {
    let stated: Vec<Interval> = ranges
        .iter()
        .map(|&(index, ..)| work.components[index].concentration)
        .collect();
    for &(index, min, max) in ranges {
        work.components[index].concentration = Interval {
            min: Percent::from_units(min),
            max: Percent::from_units(max),
        };
    }
    let result = use_it(work);
    for (&(index, ..), range) in ranges.iter().zip(stated) {
        work.components[index].concentration = range;
    }
    result
}

/// The part of an ingredient's range that can exist beside the others: the sum
/// cannot pass 100 %, and reaches it when the mixture is complete.
fn feasible(m: &Mixture, index: usize) -> (u64, u64) {
    let range = m.components[index].concentration;
    let (mut lo, mut hi) = (range.min.units(), range.max.units());
    let others = || {
        m.components
            .iter()
            .enumerate()
            .filter(move |(i, _)| *i != index)
            .map(|(_, c)| c)
    };
    let full = u128::from(Percent::FULL_UNITS);
    let least: u128 = others()
        .map(|c| u128::from(c.concentration.min.units()))
        .sum();
    let most: u128 = others()
        .map(|c| u128::from(c.concentration.max.units()))
        .sum();
    // Volume and mass percentages are not added up, and the engine refuses
    // nothing for them.
    let mixed = m.components.windows(2).any(|w| w[0].basis != w[1].basis);
    if !mixed {
        hi = hi.min(full.saturating_sub(least) as u64);
        if m.complete {
            lo = lo.max(full.saturating_sub(most) as u64);
        }
    }
    (lo, hi.max(lo))
}

/// What one ingredient alone does.
struct Single {
    /// Decided pieces, merged where neighbours give the same result.
    parts: Vec<(u64, u64, Option<String>)>,
    /// Pieces it does not settle; `None` is "not searched".
    open: Vec<(u64, u64, Option<Reason>)>,
    limit_reached: bool,
}

fn push_open(open: &mut Vec<(u64, u64, Option<Reason>)>, a: u64, b: u64, why: Option<Reason>) {
    match open.last_mut() {
        Some(last) if last.2 == why && last.1 + 1 >= a => last.1 = b,
        _ => open.push((a, b, why)),
    }
}

fn single(m: &Mixture, work: &mut Mixture, book: RuleBook, endpoint: &str, index: usize) -> Single {
    let mut at = |a: u64, b: u64| narrowed(work, &[(index, a, b)], |n| seen(n, book, endpoint));
    let mut out = Single {
        parts: Vec::new(),
        open: Vec::new(),
        limit_reached: false,
    };
    let mut spent = 0usize;
    // Depth-first, lower half first, so the pieces come out in order.
    let mut stack = vec![feasible(m, index)];
    while let Some((a, b)) = stack.pop() {
        if spent >= BUDGET {
            out.limit_reached = true;
            push_open(&mut out.open, a, b, None);
            continue;
        }
        spent += 1;
        match at(a, b) {
            Seen::Impossible => {}
            Seen::Decided(cat) => match out.parts.last_mut() {
                Some(last) if last.2 == cat && last.1 + 1 >= a => last.1 = b,
                _ => out.parts.push((a, b, cat)),
            },
            Seen::Held(reason, lo, hi) if a < b => {
                // Both ends held in the same way: something else keeps it open.
                // Stopping here can only leave a piece open, never decide one.
                spent += 2;
                let same = Seen::Held(reason, lo, hi);
                if at(a, a) == same && at(b, b) == same {
                    push_open(&mut out.open, a, b, Some(reason));
                } else {
                    let mid = a + (b - a) / 2;
                    stack.push((mid + 1, b));
                    stack.push((a, mid));
                }
            }
            Seen::Held(reason, ..) => push_open(&mut out.open, a, b, Some(reason)),
        }
    }
    out
}

enum SetResult {
    /// Every composition of the group's values that can exist is decided.
    Proven,
    /// Every sampled value is decided, but it could not be proven for all.
    Sampled,
    /// A value of the group was found that leaves it open; true when only
    /// something other than a range keeps it open.
    Refuted(bool),
}

/// A value of the group, each ingredient at one point.
fn pinned(work: &mut Mixture, book: RuleBook, endpoint: &str, set: &[usize], at: &[u64]) -> Seen {
    let ranges: Vec<_> = set.iter().zip(at).map(|(&i, &v)| (i, v, v)).collect();
    narrowed(work, &ranges, |n| seen(n, book, endpoint))
}

/// Whether knowing every concentration of `set` exactly decides it. Boundaries
/// that run across the group (sums of ingredients) cannot be proven by cutting
/// boxes, so such a group is only reported as sampled.
fn settles(
    m: &Mixture,
    work: &mut Mixture,
    book: RuleBook,
    endpoint: &str,
    set: &[usize],
    spent: &mut usize,
) -> SetResult {
    let bounds: Vec<(u64, u64)> = set.iter().map(|&i| feasible(m, i)).collect();
    // Sample first: a counterexample is cheap to find and ends the group.
    let steps: Vec<[u64; 5]> = bounds
        .iter()
        .map(|&(lo, hi)| {
            let q = (hi - lo) / 4;
            [lo, lo + q, lo + (hi - lo) / 2, hi - q, hi]
        })
        .collect();
    let mut index = vec![0usize; set.len()];
    // Middle first, then the rest.
    let order = [2, 0, 4, 1, 3];
    loop {
        *spent += 1;
        let at: Vec<u64> = index
            .iter()
            .zip(&steps)
            .map(|(&i, s)| s[order[i]])
            .collect();
        if let Seen::Held(reason, ..) = pinned(work, book, endpoint, set, &at) {
            return SetResult::Refuted(reason != Reason::Straddles);
        }
        let mut k = 0;
        while k < index.len() {
            index[k] += 1;
            if index[k] < order.len() {
                break;
            }
            index[k] = 0;
            k += 1;
        }
        if k == index.len() {
            break;
        }
    }
    let mut stack = vec![
        set.iter()
            .zip(&bounds)
            .map(|(&i, &(a, b))| (i, a, b))
            .collect::<Vec<_>>(),
    ];
    let mut used = 0;
    while let Some(b) = stack.pop() {
        if used >= PROOF_BUDGET {
            return SetResult::Sampled;
        }
        used += 1;
        *spent += 1;
        match narrowed(work, &b, |n| seen(n, book, endpoint)) {
            Seen::Decided(_) | Seen::Impossible => continue,
            Seen::Held(..) => {}
        }
        let Some((k, &(i, lo, hi))) = b
            .iter()
            .enumerate()
            .filter(|(_, r)| r.1 < r.2)
            .max_by_key(|(_, r)| r.2 - r.1)
        else {
            return SetResult::Refuted(false);
        };
        let half = lo + (hi - lo) / 2;
        for (a, z) in [(half + 1, hi), (lo, half)] {
            let mut child = b.clone();
            child[k] = (i, a, z);
            stack.push(child);
        }
    }
    SetResult::Proven
}

fn combinations(items: &[usize], size: usize) -> Vec<Vec<usize>> {
    if size == 0 {
        return vec![Vec::new()];
    }
    let mut out = Vec::new();
    for (n, &first) in items.iter().enumerate() {
        for mut rest in combinations(&items[n + 1..], size - 1) {
            rest.insert(0, first);
            out.push(rest);
        }
    }
    out
}

/// The analysis of one `straddles` outcome.
pub(crate) fn resolve(m: &Mixture, book: RuleBook, outcome: &Outcome) -> Option<Resolution> {
    let Verdict::Undetermined {
        reason: Reason::Straddles,
        ..
    } = outcome.verdict
    else {
        return None;
    };
    let endpoint = outcome.endpoint.as_str();
    let ranged: Vec<usize> = (0..m.components.len())
        .filter(|i| m.components[*i].concentration.min < m.components[*i].concentration.max)
        .collect();
    let percent = Percent::from_units;
    let mut pivotal = Vec::new();
    let mut partial = Vec::new();
    let mut limit_reached = false;
    let mut missing = false;
    let mut work = m.clone();
    for &i in &ranged {
        let found = single(m, &mut work, book, endpoint, i);
        limit_reached |= found.limit_reached;
        missing |= found
            .open
            .iter()
            .any(|o| o.2.is_some_and(|r| r != Reason::Straddles));
        if found.parts.is_empty() {
            continue;
        }
        let c = &m.components[i];
        let parts = found
            .parts
            .into_iter()
            .map(|(a, b, category)| Part {
                min: percent(a),
                max: percent(b),
                category,
            })
            .collect();
        if found.open.is_empty() {
            pivotal.push(Pivot {
                component_id: c.id.clone(),
                stated: c.concentration,
                parts,
            });
        } else {
            let open = found
                .open
                .into_iter()
                .map(|(a, b, reason)| Open {
                    min: percent(a),
                    max: percent(b),
                    reason,
                    needs: if reason == Some(Reason::UnknownComponents) {
                        narrowed(&mut work, &[(i, a, b)], |n| {
                            crate::engine::unclassified(n, endpoint)
                        })
                    } else {
                        Vec::new()
                    },
                })
                .collect();
            partial.push(Partial {
                component_id: c.id.clone(),
                stated: c.concentration,
                parts,
                open,
            });
        }
    }

    let mut sets: Vec<Group> = Vec::new();
    let mut only_missing = false;
    if pivotal.is_empty() {
        let mut spent = 0usize;
        let mut straddled = false;
        let mut refuted_by_data = false;
        'sizes: for size in 2..=MAX_SET.min(ranged.len()) {
            for set in combinations(&ranged, size) {
                if spent >= SET_BUDGET {
                    limit_reached = true;
                    break 'sizes;
                }
                let proven = match settles(m, &mut work, book, endpoint, &set, &mut spent) {
                    SetResult::Proven => true,
                    SetResult::Sampled => false,
                    SetResult::Refuted(data) => {
                        refuted_by_data |= data;
                        straddled |= !data;
                        continue;
                    }
                };
                sets.push(Group {
                    component_ids: set.iter().map(|&i| m.components[i].id.clone()).collect(),
                    proven,
                });
            }
            if !sets.is_empty() {
                break;
            }
        }
        only_missing = refuted_by_data && !straddled;
    }

    let status = if !pivotal.is_empty() {
        ResolutionStatus::OneIngredient
    } else if !sets.is_empty() {
        ResolutionStatus::SeveralIngredients
    } else if !partial.is_empty() {
        ResolutionStatus::Partly
    } else if limit_reached {
        ResolutionStatus::SearchLimit
    } else if only_missing || (ranged.len() == 1 && missing) {
        ResolutionStatus::MissingData
    } else {
        ResolutionStatus::MoreThanThree
    };
    let advice = advice(status, &pivotal, &partial, &sets);
    Some(Resolution {
        status,
        ranged_components: ranged.len(),
        pivotal,
        partial,
        sets,
        limit_reached,
        advice,
    })
}

fn advice(
    status: ResolutionStatus,
    pivotal: &[Pivot],
    partial: &[Partial],
    sets: &[Group],
) -> String {
    let join = |v: Vec<String>| v.join(" or ");
    match status {
        ResolutionStatus::OneIngredient => format!(
            "stating the concentration of {} more exactly settles the result",
            join(pivotal.iter().map(|p| p.component_id.clone()).collect())
        ),
        ResolutionStatus::SeveralIngredients => {
            let names = |proven: bool| {
                join(
                    sets.iter()
                        .filter(|g| g.proven == proven)
                        .map(|g| g.component_ids.join(" and "))
                        .collect(),
                )
            };
            if sets.iter().any(|g| g.proven) {
                format!(
                    "stating the concentrations of {} more exactly settles the result",
                    names(true)
                )
            } else {
                format!(
                    "stating the concentrations of {} more exactly settled the result at every sampled value; this is not proven for all values",
                    names(false)
                )
            }
        }
        ResolutionStatus::Partly => format!(
            "stating the concentration of {} more exactly settles the result only for part of its range; see the open ranges for what else is needed",
            join(partial.iter().map(|p| p.component_id.clone()).collect())
        ),
        ResolutionStatus::MissingData => {
            "narrowing the ranges does not settle the result; a missing classification or input has to be stated".to_string()
        }
        ResolutionStatus::MoreThanThree => {
            "no group of up to three ingredients was found to settle the result".to_string()
        }
        ResolutionStatus::SearchLimit => {
            "the search ended at its limit; it is not known whether narrowing the ranges settles the result".to_string()
        }
    }
}
