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

/// Evaluations of the engine spent on one ingredient. Enough for every boundary
/// of a range down to one unit (10^-9 percent) in the usual case; when the budget
/// ends, the part not yet settled is left out, never guessed.
const BUDGET: usize = 300;

/// The result of an endpoint when an ingredient is known to lie in a sub-range.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Seen {
    /// Decided: the category, or `None` for "not classified".
    Decided(Option<String>),
    Held,
}

fn seen(m: &Mixture, book: RuleBook, endpoint: &str) -> Seen {
    // An input the engine refuses (for example a complete mixture that can no
    // longer add up to 100 %) is not a composition that can exist.
    match crate::engine::classify_endpoint(m, book, endpoint) {
        Ok(Some(o)) => match &o.verdict {
            Verdict::Classified { category } => Seen::Decided(Some(category.clone())),
            Verdict::NotClassified => Seen::Decided(None),
            Verdict::Undetermined { .. } => Seen::Held,
        },
        _ => Seen::Held,
    }
}

fn narrowed(m: &Mixture, index: usize, min: u64, max: u64) -> Mixture {
    let mut copy = m.clone();
    copy.components[index].concentration = Interval {
        min: Percent::from_units(min),
        max: Percent::from_units(max),
    };
    copy
}

/// Sub-ranges of component `index` in which `endpoint` is decided, merged where
/// neighbours give the same result. Empty when the budget ends first.
fn decided_parts(
    m: &Mixture,
    book: RuleBook,
    endpoint: &str,
    index: usize,
) -> Vec<(u64, u64, Option<String>)> {
    let range = m.components[index].concentration;
    let (lo, hi) = (range.min.units(), range.max.units());
    let mut spent = 0usize;
    let mut parts: Vec<(u64, u64, Option<String>)> = Vec::new();
    // Depth-first, lower half first, so the parts come out in order.
    let mut stack = vec![(lo, hi)];
    while let Some((a, b)) = stack.pop() {
        if spent >= BUDGET {
            return Vec::new();
        }
        spent += 1;
        match seen(&narrowed(m, index, a, b), book, endpoint) {
            Seen::Decided(cat) => match parts.last_mut() {
                Some(last) if last.2 == cat && last.1 + 1 >= a => last.1 = b,
                _ => parts.push((a, b, cat)),
            },
            Seen::Held if a < b => {
                let mid = a + (b - a) / 2;
                stack.push((mid + 1, b));
                stack.push((a, mid));
            }
            // A single value that is still held: another range or another input
            // keeps it open, and this ingredient cannot settle it alone.
            Seen::Held => {}
        }
    }
    parts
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
    let mut pivotal = Vec::new();
    let ranged: Vec<usize> = (0..m.components.len())
        .filter(|i| m.components[*i].concentration.min < m.components[*i].concentration.max)
        .collect();
    for i in &ranged {
        let parts = decided_parts(m, book, &outcome.endpoint, *i);
        // Only an ingredient that settles the result over all of its range
        // counts as pivotal; a partly settled one is noted by its parts alone.
        let range = m.components[*i].concentration;
        let covers = parts.first().is_some_and(|p| p.0 == range.min.units())
            && parts.last().is_some_and(|p| p.1 == range.max.units())
            && parts.windows(2).all(|w| w[0].1 + 1 >= w[1].0);
        if covers {
            pivotal.push(Pivot {
                component_id: m.components[*i].id.clone(),
                stated: range,
                parts: parts
                    .into_iter()
                    .map(|(a, b, category)| Part {
                        min: Percent::from_units(a),
                        max: Percent::from_units(b),
                        category,
                    })
                    .collect(),
            });
        }
    }
    let advice = if pivotal.is_empty() {
        "no single ingredient settles the result; the ranges of several ingredients have to be narrowed together, or the missing data stated".to_string()
    } else {
        format!(
            "stating the concentration of {} more exactly settles the result",
            pivotal
                .iter()
                .map(|p| p.component_id.as_str())
                .collect::<Vec<_>>()
                .join(" or ")
        )
    };
    Some(Resolution {
        ranged_components: ranged.len(),
        pivotal,
        advice,
    })
}
