use crate::model::*;
use crate::tables::{self, BOOK, BOOK_JIS};
use chemilva_core::{Error, Percent};
use chemilva_ghs::{ClassificationState, canonical, endpoint_key};
use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Sel {
    Lower,
    Upper,
}

/// Percent units as a wide integer; all threshold comparisons are exact.
fn pc(text: &str) -> u128 {
    text.parse::<Percent>().map_or(0, |p| u128::from(p.units()))
}

fn conc(c: &Component, sel: Sel) -> u128 {
    let p = match sel {
        Sel::Lower => c.concentration.min,
        Sel::Upper => c.concentration.max,
    };
    u128::from(p.units())
}

/// Hazard classes that have no numbered category: published as `classified`
/// (or `not classified`).
const FLAG_KEYS: [&str; 5] = ["lactation", "pbt", "vpvb", "pmt", "vpvm"];

enum Seen {
    Cats(Rc<[String]>),
    /// Published as outside the scope of classification: contributes nothing.
    Clear,
    /// Published as "not classified". Contributes nothing, except to the JIS
    /// acute toxicity sum, where it stands for the category 5 range.
    NotClassified,
    /// Missing, unrecognised or "classification not possible".
    Unknown,
}

/// How a published string reads. Reading folds and parses the text, and one
/// classification asks for the same strings many times.
#[derive(Default)]
struct Memo {
    depth: usize,
    keys: HashMap<String, Option<&'static str>>,
    values: HashMap<String, (ClassificationState, Rc<[String]>)>,
}

thread_local! {
    static MEMO: RefCell<Memo> = RefCell::default();
}

/// Keeps what has been read until the outermost holder goes, so that nothing
/// outlives the call that asked for it.
pub(crate) struct Reading(());

impl Reading {
    pub(crate) fn start() -> Self {
        MEMO.with(|m| m.borrow_mut().depth += 1);
        Self(())
    }
}

impl Drop for Reading {
    fn drop(&mut self) {
        MEMO.with(|m| {
            let mut m = m.borrow_mut();
            m.depth -= 1;
            if m.depth == 0 {
                *m = Memo::default();
            }
        });
    }
}

fn key_of(name: &str) -> Option<&'static str> {
    MEMO.with(|m| {
        let mut m = m.borrow_mut();
        if let Some(&key) = m.keys.get(name) {
            return key;
        }
        let key = endpoint_key(name);
        if m.depth > 0 {
            m.keys.insert(name.into(), key);
        }
        key
    })
}

fn read(raw: &str) -> (ClassificationState, Rc<[String]>) {
    MEMO.with(|m| {
        let mut m = m.borrow_mut();
        if let Some(value) = m.values.get(raw) {
            return value.clone();
        }
        let read = canonical(raw);
        let categories: Rc<[String]> = read.categories.into_iter().map(|c| c.token).collect();
        let value = (read.state, categories);
        if m.depth > 0 {
            m.values.insert(raw.into(), value.clone());
        }
        value
    })
}

fn seen(c: &Component, key: &str) -> Seen {
    let Some((_, raw)) = c
        .classifications
        .iter()
        .find(|(k, _)| k.as_str() == key || key_of(k) == Some(key))
    else {
        return Seen::Unknown;
    };
    if FLAG_KEYS.contains(&key) {
        let t = raw.trim().to_lowercase();
        if matches!(t.as_str(), "classified" | "yes" | "lact." | "lactation") {
            return Seen::Cats(Rc::from(["classified".to_string()]));
        }
    }
    let (state, categories) = read(raw);
    match state {
        ClassificationState::Classified => Seen::Cats(categories),
        ClassificationState::NotClassified => Seen::NotClassified,
        ClassificationState::OutOfScope => Seen::Clear,
        _ => Seen::Unknown,
    }
}

/// Severity order: smaller is more severe (`1A`, `1`, `1B`, `2`, ...).
fn severity(cat: &str) -> (char, u8) {
    let digit = cat.chars().next().unwrap_or('9');
    let letter = match cat.chars().nth(1) {
        Some('A') => 0,
        None => 1,
        Some('B') => 2,
        _ => 3,
    };
    (digit, letter)
}

fn severest(cats: impl Iterator<Item = String>) -> Option<String> {
    cats.min_by_key(|c| severity(c))
}

#[derive(Default)]
struct Eval {
    cat: Option<String>,
    /// Unknown-ingredient share that could still change a "no category" result.
    unknown: u128,
    missing: Option<String>,
    unsupported: Option<String>,
    contributions: Vec<Contribution>,
    limitations: BTreeSet<String>,
    /// Smallest ingredient share (percent units) that can still change the
    /// result of this endpoint: the lowest generic limit, or 1 %.
    relevant: Option<u128>,
    /// How the concentration ranges were searched, where they were.
    search: Option<Search>,
}

/// Maximum share (percent units) that is unknown for this endpoint: relevant
/// ingredients without a usable classification (1 % or more unless the class has
/// a lower limit), plus anything the listed components do not account for.
fn unknown_possible(m: &Mixture, is_unknown: &dyn Fn(&Component) -> bool) -> u128 {
    unknown_possible_at(m, is_unknown, pc("1"))
}

fn unknown_possible_at(
    m: &Mixture,
    is_unknown: &dyn Fn(&Component) -> bool,
    relevant: u128,
) -> u128 {
    let listed: u128 = m.components.iter().map(|c| conc(c, Sel::Lower)).sum();
    let unaccounted = if m.complete {
        0
    } else {
        u128::from(Percent::FULL_UNITS).saturating_sub(listed)
    };
    let unknown: u128 = m
        .components
        .iter()
        .filter(|c| conc(c, Sel::Upper) >= relevant && is_unknown(c))
        .map(|c| conc(c, Sel::Upper))
        .sum();
    unknown + unaccounted
}

/// Published specific concentration limits of this ingredient for this endpoint
/// (Annex I 1.1.2.3): they replace the generic limits of the categories they
/// name, for this ingredient only.
fn specific_limits<'a>(c: &'a Component, key: &str) -> Option<&'a [SpecificLimit]> {
    c.specific_limits
        .iter()
        .find(|(k, _)| k.as_str() == key || key_of(k) == Some(key))
        .map(|(_, v)| v.as_slice())
}

/// The lowest specific limit any ingredient states for this endpoint, so that a
/// limit below the generic one also lowers the share that can still matter.
fn lowest_specific_limit(m: &Mixture, key: &str) -> Option<u128> {
    m.components
        .iter()
        .filter_map(|c| specific_limits(c, key))
        .flatten()
        .map(|l| u128::from(l.min.units()))
        .min()
}

/// Categories an ingredient reaches through its own published limits.
fn by_specific_limits(c: &Component, key: &str, sel: Sel) -> Vec<String> {
    let x = conc(c, sel);
    specific_limits(c, key)
        .unwrap_or(&[])
        .iter()
        .filter(|l| x >= u128::from(l.min.units()))
        .map(|l| l.category.clone())
        .collect()
}

/// Note to the concentration tables: an ingredient whose own limits are
/// published is evaluated against them and leaves the sums (Annex I 1.1.2.3).
fn apart_from_the_sums(m: &Mixture, key: &str) -> bool {
    m.components
        .iter()
        .any(|c| specific_limits(c, key).is_some())
}

/// The summation and additivity rules have no place for a published limit of a
/// single ingredient, so a mixture that states one is not classified by them.
fn summation_blocked(m: &Mixture, key: &str) -> Option<String> {
    let ids: Vec<&str> = m
        .components
        .iter()
        .filter(|c| specific_limits(c, key).is_some_and(|l| !l.is_empty()))
        .map(|c| c.id.as_str())
        .collect();
    (!ids.is_empty()).then(|| {
        format!(
            "{key}: specific concentration limits are published for {} and this class is decided by summation or by the additivity formula, which they do not fit",
            ids.join(", ")
        )
    })
}

fn is_unknown(key: &'static str) -> impl Fn(&Component) -> bool {
    move |c| matches!(seen(c, key), Seen::Unknown)
}

fn contribution(c: &Component, category: &str, factor: Option<u32>) -> Contribution {
    Contribution {
        component_id: c.id.clone(),
        category: category.into(),
        concentration: c.concentration,
        factor,
    }
}

struct Tier {
    limit: Result<u128, &'static str>,
    cat: &'static str,
}
fn tier(limit: &str, cat: &'static str) -> Tier {
    Tier {
        limit: Ok(pc(limit)),
        cat,
    }
}

/// "At least one ingredient at or above its generic concentration limit."
fn per_component(
    m: &Mixture,
    sel: Sel,
    key: &'static str,
    supported: &dyn Fn(&str) -> bool,
    tiers: &dyn Fn(&str) -> Vec<Tier>,
) -> Eval {
    per_component_at(m, sel, key, supported, tiers, pc("1"))
}

/// As [`per_component`], with the smallest share that can matter.
fn per_component_at(
    m: &Mixture,
    sel: Sel,
    key: &'static str,
    supported: &dyn Fn(&str) -> bool,
    tiers: &dyn Fn(&str) -> Vec<Tier>,
    relevant: u128,
) -> Eval {
    let relevant = lowest_specific_limit(m, key).map_or(relevant, |l| l.min(relevant));
    let mut e = Eval {
        relevant: Some(relevant),
        ..Eval::default()
    };
    let mut found = Vec::new();
    let mut needs = None;
    for c in &m.components {
        let x = conc(c, sel);
        if let Seen::Cats(tokens) = seen(c, key) {
            let published = specific_limits(c, key).unwrap_or(&[]);
            // A published limit for a category the ingredient's own categories do
            // not reach is a classification of its own (Annex VI states it for
            // the mixture, e.g. lead compounds: Repr. 2 at C ≥ 2.5 %).
            let own_tiers: Vec<&str> = tokens
                .iter()
                .flat_map(|t| tiers(t).into_iter().map(|tr| tr.cat))
                .collect();
            for l in published {
                if !own_tiers.contains(&l.category.as_str()) && x >= u128::from(l.min.units()) {
                    found.push(l.category.clone());
                    if sel == Sel::Upper {
                        e.contributions.push(contribution(c, &l.category, None));
                    }
                }
            }
            for t in tokens.iter() {
                if !supported(t) && x >= relevant {
                    e.unsupported = Some(format!("{key}: category {t} is not evaluated"));
                }
                for tr in tiers(t) {
                    // A published limit for this category replaces the generic one.
                    let own = published
                        .iter()
                        .find(|l| l.category == tr.cat || l.category == *t)
                        .map(|l| u128::from(l.min.units()));
                    if own.is_some() {
                        e.limitations.insert(format!(
                            "{}: the specific concentration limits published for it are used instead of the generic ones",
                            c.id
                        ));
                    }
                    match own.map_or(tr.limit, Ok) {
                        Ok(limit) if x >= limit => {
                            found.push(tr.cat.to_string());
                            if sel == Sel::Upper {
                                e.contributions.push(contribution(c, t, None));
                            }
                        }
                        Ok(_) => {}
                        Err(msg) => needs = Some(msg),
                    }
                }
            }
        }
    }
    e.cat = severest(found.into_iter());
    if e.cat.is_none() {
        e.missing = needs.map(str::to_string);
    }
    e.unknown = unknown_possible_at(m, &is_unknown(key), relevant);
    e
}

thread_local! {
    /// While set, only this endpoint is evaluated (see [`classify_endpoint`]).
    static ONLY: RefCell<Option<String>> = const { RefCell::new(None) };
}

fn skipped(key: &str) -> bool {
    ONLY.with(|o| o.borrow().as_deref().is_some_and(|only| only != key))
}

/// A placeholder for an endpoint that was not asked for.
fn skipped_outcome(key: &str, rule: &str) -> Outcome {
    Outcome {
        endpoint: key.into(),
        verdict: Verdict::NotClassified,
        rule: rule.into(),
        cutoffs: Vec::new(),
        contributions: Vec::new(),
        limitations: BTreeSet::new(),
        search: None,
        resolution: None,
    }
}

/// Ingredients large enough to matter that have no usable classification for an
/// endpoint, to name what is missing.
pub(crate) fn unclassified(m: &Mixture, key: &str) -> Vec<String> {
    m.components
        .iter()
        .filter(|c| {
            c.concentration.max >= Percent::from_units(100_000_000)
                && matches!(seen(c, key), Seen::Unknown)
        })
        .map(|c| c.id.clone())
        .collect()
}

/// The outcome of one endpoint only, for the analysis of a held result that
/// classifies the same mixture many times. The result is the one `classify`
/// gives for that endpoint, except that the detail of an acute toxicity result
/// may count fewer compositions: the search leaves out what cannot change the
/// categories. A unit test checks this.
pub(crate) fn classify_endpoint(
    mixture: &Mixture,
    book: RuleBook,
    endpoint: &str,
) -> Result<Option<Outcome>, Error> {
    struct Reset;
    impl Drop for Reset {
        fn drop(&mut self) {
            ONLY.with(|o| *o.borrow_mut() = None);
        }
    }
    ONLY.with(|o| *o.borrow_mut() = Some(endpoint.to_string()));
    let _reset = Reset;
    let report = classify(mixture, book)?;
    Ok(report.outcomes.into_iter().find(|o| o.endpoint == endpoint))
}

fn finish(
    key: &str,
    rule: &str,
    cutoffs: &[&str],
    m: &Mixture,
    f: &dyn Fn(Sel) -> Eval,
) -> Outcome {
    if skipped(key) {
        return skipped_outcome(key, rule);
    }
    finish_pair(key, rule, cutoffs, m, &|| (f(Sel::Lower), f(Sel::Upper)))
}

/// As [`finish`], for an endpoint that computes the mildest and the most severe
/// result in one pass (the acute toxicity search), so that it is not done twice.
fn finish_pair(
    key: &str,
    rule: &str,
    cutoffs: &[&str],
    m: &Mixture,
    f: &dyn Fn() -> (Eval, Eval),
) -> Outcome {
    if skipped(key) {
        return skipped_outcome(key, rule);
    }
    let (lo, hi) = f();
    let mut limitations = hi.limitations.clone();
    limitations.insert("no test data on the mixture, bridging or expert judgement applied".into());
    let undetermined =
        |reason, detail: String, a: Option<String>, b: Option<String>| Verdict::Undetermined {
            reason,
            detail,
            at_lower: a,
            at_upper: b,
        };
    let verdict = if lo.cat != hi.cat {
        undetermined(
            Reason::Straddles,
            match &hi.search {
                Some(s) => format!(
                    "the stated concentration ranges reach different results ({} ranged components, {} compositions evaluated)",
                    s.ranged_components, s.points_evaluated
                ),
                None => "the stated concentration ranges reach different results".into(),
            },
            lo.cat.clone(),
            hi.cat.clone(),
        )
    } else if let Some(msg) = &hi.missing {
        undetermined(Reason::MissingInput, msg.clone(), None, None)
    } else if let Some(cat) = &hi.cat {
        if hi.unknown >= hi.relevant.unwrap_or(pc("1")) {
            limitations.insert(format!(
                "up to {} percent unknown or unaccounted; a more severe category is possible",
                Percent::from_units(hi.unknown.min(u128::from(Percent::FULL_UNITS)) as u64)
            ));
        }
        Verdict::Classified {
            category: cat.clone(),
        }
    } else if let Some(msg) = &hi.unsupported {
        undetermined(Reason::UnsupportedInput, msg.clone(), None, None)
    } else if hi.unknown >= hi.relevant.unwrap_or(pc("1")) {
        undetermined(
            Reason::UnknownComponents,
            format!(
                "up to {} percent has no usable classification for this endpoint",
                Percent::from_units(hi.unknown.min(u128::from(Percent::FULL_UNITS)) as u64)
            ),
            None,
            None,
        )
    } else {
        Verdict::NotClassified
    };
    let _ = m;
    Outcome {
        endpoint: key.into(),
        verdict,
        rule: rule.into(),
        cutoffs: cutoffs.iter().map(|s| (*s).into()).collect(),
        contributions: hi.contributions,
        limitations,
        search: hi.search,
        resolution: None,
    }
}

fn skin(m: &Mixture, sel: Sel) -> Eval {
    let key = "skin_corrosion_irritation";
    // Corrosive sums per published sub-category (1A, 1B, 1C, 1 unsubdivided).
    let (mut sub, mut c2, mut n1, mut n2) = ([0u128; 4], 0u128, 0u128, 0u128);
    let mut e = Eval::default();
    let mut published = Vec::new();
    for c in &m.components {
        let x = conc(c, sel);
        if specific_limits(c, key).is_some() {
            published.extend(by_specific_limits(c, key, sel));
            if sel == Sel::Upper {
                for cat in by_specific_limits(c, key, sel) {
                    e.contributions.push(contribution(c, &cat, None));
                }
            }
            continue;
        }
        if let Seen::Cats(t) = seen(c, key) {
            let corrosive = severest(
                t.iter()
                    .filter(|t| matches!(t.as_str(), "1" | "1A" | "1B" | "1C"))
                    .cloned(),
            );
            let irritant = t.iter().any(|t| t == "2");
            let label;
            if let Some(cat) = corrosive {
                if c.additivity_not_applicable {
                    n1 += x;
                } else {
                    sub[match cat.as_str() {
                        "1A" => 0,
                        "1B" => 1,
                        "1C" => 2,
                        _ => 3,
                    }] += x;
                }
                label = cat;
            } else if irritant {
                // Only an ingredient of 1 % or more is considered (Annex I 3.2.3.3.1,
                // JIS Z 7252 table 9); a corrosive is the exception.
                if c.additivity_not_applicable {
                    n2 += x;
                } else if x >= pc("1") {
                    c2 += x;
                }
                label = "2".into();
            } else {
                continue;
            }
            if sel == Sel::Upper {
                e.contributions.push(contribution(c, &label, None));
            }
        }
    }
    let c1: u128 = sub.iter().sum();
    e.cat = if n1 >= pc("1") {
        Some("1".into())
    } else if c1 >= pc("5") {
        // Table 3.2.3, note: a sub-category needs its own cumulative sum of at
        // least 5 %; an ingredient without sub-category makes it plain "1".
        Some(
            if sub[3] > 0 {
                "1"
            } else if sub[0] >= pc("5") {
                "1A"
            } else if sub[0] + sub[1] >= pc("5") {
                "1B"
            } else {
                "1C"
            }
            .into(),
        )
    } else if c1 >= pc("1") || c2 >= pc("10") || 10 * c1 + c2 >= pc("10") || n2 >= pc("3") {
        Some("2".into())
    } else {
        None
    };
    e.cat = severest(e.cat.clone().into_iter().chain(published));
    note_specific_limits(m, key, &mut e);
    e.unknown = unknown_possible(m, &is_unknown(key));
    e
}

/// Says in the outcome that an ingredient left the sums.
fn note_specific_limits(m: &Mixture, key: &str, e: &mut Eval) {
    if apart_from_the_sums(m, key) {
        e.limitations.insert(
            "an ingredient whose own concentration limits are published is evaluated against them and does not enter the sums of this class"
                .into(),
        );
    }
}

fn eye(m: &Mixture, sel: Sel) -> Eval {
    let (mut c1, mut c2, mut n1, mut n2) = (0u128, 0u128, 0u128, 0u128);
    let mut e = Eval::default();
    let mut published = Vec::new();
    for c in &m.components {
        let x = conc(c, sel);
        // Skin corrosives count towards eye damage, so a published limit for
        // either class takes this ingredient out of the sums as well.
        if specific_limits(c, "serious_eye_damage_irritation").is_some()
            || specific_limits(c, "skin_corrosion_irritation").is_some()
        {
            let mut cats = by_specific_limits(c, "serious_eye_damage_irritation", sel);
            // A published skin corrosion limit of category 1 is eye category 1.
            if by_specific_limits(c, "skin_corrosion_irritation", sel)
                .iter()
                .any(|t| t.starts_with('1'))
            {
                cats.push("1".into());
            }
            if sel == Sel::Upper {
                for cat in &cats {
                    e.contributions.push(contribution(c, cat, None));
                }
            }
            published.extend(cats);
            continue;
        }
        let skin_corrosive = matches!(seen(c, "skin_corrosion_irritation"),
            Seen::Cats(t) if t.iter().any(|t| matches!(t.as_str(), "1" | "1A" | "1B" | "1C")));
        let eye_tokens = match seen(c, "serious_eye_damage_irritation") {
            Seen::Cats(t) => t,
            _ => Rc::default(),
        };
        // An ingredient that is both skin corrosive and eye category 1 counts once.
        let corrosive = skin_corrosive || eye_tokens.iter().any(|t| t == "1");
        let irritant = eye_tokens.iter().any(|t| t.starts_with('2'));
        // An irritant below 1 % is not a considered ingredient (Annex I 3.3.3.3.1,
        // JIS Z 7252 table 11); a corrosive is the exception.
        let irritant = irritant && (x >= pc("1") || c.additivity_not_applicable);
        let (slot, label) = match (corrosive, irritant, c.additivity_not_applicable) {
            (true, _, false) => (&mut c1, "1"),
            (true, _, true) => (&mut n1, "1"),
            (false, true, false) => (&mut c2, "2"),
            (false, true, true) => (&mut n2, "2"),
            _ => continue,
        };
        *slot += x;
        if sel == Sel::Upper {
            e.contributions.push(contribution(c, label, None));
        }
    }
    e.cat = if c1 >= pc("3") || n1 >= pc("1") {
        Some("1".into())
    } else if c1 >= pc("1") || c2 >= pc("10") || 10 * c1 + c2 >= pc("10") || n2 >= pc("3") {
        Some("2".into())
    } else {
        None
    };
    e.cat = severest(e.cat.clone().into_iter().chain(published));
    note_specific_limits(m, "serious_eye_damage_irritation", &mut e);
    note_specific_limits(m, "skin_corrosion_irritation", &mut e);
    // Unknown unless the eye class is stated or the skin class says "corrosive":
    // only a skin corrosive is known to damage the eye (category 1). A skin
    // irritant (category 2) or "not classified" says nothing about the eye.
    e.unknown = unknown_possible(m, &|c| {
        matches!(seen(c, "serious_eye_damage_irritation"), Seen::Unknown)
            && !matches!(seen(c, "skin_corrosion_irritation"), Seen::Cats(t)
                if t.iter().any(|t| matches!(t.as_str(), "1" | "1A" | "1B" | "1C")))
    });
    e
}

fn aspiration(m: &Mixture, sel: Sel) -> Eval {
    let key = "aspiration_hazard";
    let mut e = Eval::default();
    let mut sum = 0u128;
    let mut published = Vec::new();
    for c in &m.components {
        let x = conc(c, sel);
        if specific_limits(c, key).is_some() {
            published.extend(by_specific_limits(c, key, sel));
            continue;
        }
        if x >= pc("1") && matches!(seen(c, key), Seen::Cats(t) if t.iter().any(|t| t == "1")) {
            sum += x;
            if sel == Sel::Upper {
                e.contributions.push(contribution(c, "1", None));
            }
        }
    }
    if sum >= pc("10") {
        match m.kinematic_viscosity_40c {
            Some(v) if v <= 20.5 => e.cat = Some("1".into()),
            Some(_) => {}
            None => e.missing = Some("kinematic viscosity at 40 °C is needed".into()),
        }
    }
    if !published.is_empty() {
        match m.kinematic_viscosity_40c {
            Some(v) if v <= 20.5 => {
                e.cat = Some("1".into());
                e.missing = None;
            }
            Some(_) => {}
            None => e.missing = Some("kinematic viscosity at 40 °C is needed".into()),
        }
    }
    note_specific_limits(m, key, &mut e);
    e.limitations
        .insert("a mixture that separates into layers is not evaluated per layer".into());
    e.unknown = unknown_possible(m, &is_unknown(key));
    e
}

fn aquatic_acute(m: &Mixture, sel: Sel, jis: bool) -> Eval {
    let key = "aquatic_acute";
    if let Some(msg) = summation_blocked(m, key) {
        return Eval {
            unsupported: Some(msg),
            ..Eval::default()
        };
    }
    let mut e = Eval::default();
    let (mut s, mut assumed) = ([0u128; 3], false);
    for c in &m.components {
        let Seen::Cats(tokens) = seen(c, key) else {
            continue;
        };
        for t in tokens.iter() {
            // CLP knows only Acute 1; JIS adds Acute 2 and 3.
            let Some(i) = ["1", "2", "3"]
                .iter()
                .position(|k| *k == t)
                .filter(|i| jis || *i == 0)
            else {
                continue;
            };
            let f = if i == 0 {
                assumed |= c.m_acute.is_none();
                c.m_acute.unwrap_or(1)
            } else {
                1
            };
            s[i] += conc(c, sel) * u128::from(f);
            if sel == Sel::Upper {
                e.contributions
                    .push(contribution(c, t, (i == 0).then_some(f)));
            }
        }
    }
    let limit = pc("25");
    e.cat = if s[0] >= limit {
        Some("1".into())
    } else if jis && 10 * s[0] + s[1] >= limit {
        Some("2".into())
    } else if jis && 100 * s[0] + 10 * s[1] + s[2] >= limit {
        Some("3".into())
    } else {
        None
    };
    if assumed && s[0] > 0 && e.cat.as_deref() != Some("1") {
        e.missing = Some("the M-factor of an Acute 1 ingredient is not stated (1 assumed)".into());
    }
    e.unknown = unknown_possible(m, &is_unknown(key));
    e
}

fn aquatic_chronic(m: &Mixture, sel: Sel) -> Eval {
    let key = "aquatic_chronic";
    if let Some(msg) = summation_blocked(m, key) {
        return Eval {
            unsupported: Some(msg),
            ..Eval::default()
        };
    }
    let mut e = Eval::default();
    let (mut s, mut assumed) = ([0u128; 4], false);
    for c in &m.components {
        let Seen::Cats(tokens) = seen(c, key) else {
            continue;
        };
        for t in tokens.iter() {
            let Some(i) = ["1", "2", "3", "4"].iter().position(|k| *k == t) else {
                continue;
            };
            let f = if i == 0 {
                assumed |= c.m_chronic.is_none();
                c.m_chronic.unwrap_or(1)
            } else {
                1
            };
            s[i] += conc(c, sel) * u128::from(f);
            if sel == Sel::Upper {
                e.contributions
                    .push(contribution(c, t, (i == 0).then_some(f)));
            }
        }
    }
    let limit = pc("25");
    e.cat = if s[0] >= limit {
        Some("1".into())
    } else if 10 * s[0] + s[1] >= limit {
        Some("2".into())
    } else if 100 * s[0] + 10 * s[1] + s[2] >= limit {
        Some("3".into())
    } else if s.iter().sum::<u128>() >= limit {
        Some("4".into())
    } else {
        None
    };
    // An assumed factor of 1 is a lower bound: only Chronic 1 is then certain.
    if assumed && s[0] > 0 && e.cat.as_deref() != Some("1") {
        e.missing = Some("the M-factor of a Chronic 1 ingredient is not stated (1 assumed)".into());
    }
    e.unknown = unknown_possible(m, &is_unknown(key));
    e
}

/// One component of the acute toxicity sum. Concentrations are percent units, at
/// most 10^11 each, so an `i64` holds the total of any number of components that
/// fits in memory.
struct Part {
    lo: i64,
    hi: i64,
    /// ATE in the unit of the route; `None` when the component adds nothing.
    ate: Option<f64>,
    /// Unknown acute toxicity and at least 1 %: counts towards the unknown share.
    unknown: bool,
}

/// The sums of a composition that the search needs, updated by the one
/// component that changes instead of being added up again at every point.
#[derive(Clone, Copy, Default)]
struct Sums {
    /// All listed components, exact.
    total: i64,
    /// The components of unknown acute toxicity, exact.
    unknown: i64,
    /// Concentration / ATE. The order of the additions differs from
    /// `category_at`, so this may be off in the last digits: it only ever rules
    /// a point out, with a margin, and never decides a category.
    toxicity: f64,
}

impl Sums {
    fn with(self, part: &Part, x: i64) -> Self {
        Self {
            total: self.total + x,
            unknown: self.unknown + if part.unknown { x } else { 0 },
            toxicity: self.toxicity
                + part
                    .ate
                    .map_or(0.0, |v| (x as f64 / Percent::SCALE as f64) / v),
        }
    }
}

/// What choosing one end of a range adds to the sums.
struct Step {
    i: usize,
    ends: [(i64, Sums); 2],
}

/// The corners of a box of ranges, in the order of a binary counter whose lowest
/// bit is the first of `others`. The sums are carried along, so a corner costs no
/// pass over the components, and a branch whose totals all lie outside `bounds`
/// is left out as a whole.
struct Corners {
    others: Vec<Step>,
    /// `least[d]`, `most[d]`: what the first `d` of `others` add to the total.
    least: Vec<i64>,
    most: Vec<i64>,
    bounds: (i64, i64),
    /// The corner: components not in `others` keep the value given here.
    x: Vec<i64>,
    /// Set where only the span of categories is wanted, not the number of
    /// points: a branch whose points all lie within the span found so far is
    /// then left out as a whole.
    prune: Option<Prune>,
}

/// Bounds on the toxicity sum and the unknown share of every point below a
/// node of [`Corners`], which `Scan::covers` can be asked about at once.
///
/// A free component fills the sum up to 100 %, so both quantities are written
/// as a constant plus what each of the other components adds to them: with
/// `rate` the toxicity per percent of the free component and `share` 1 if it is
/// unknown, `toxicity = sums.toxicity + rate * (100 - total)` and
/// `unknown = sums.unknown + share * (full - total)`.
struct Prune {
    rate: f64,
    share: i64,
    toxicity_base: f64,
    unknown_base: i64,
    /// Rounding allowance of the toxicity bounds.
    slack: f64,
    /// Least and most that the first `d` of `others` add.
    toxicity: Vec<(f64, f64)>,
    unknown: Vec<(i64, i64)>,
    ten: i64,
    limits: [f64; 4],
    margin: f64,
    /// Whether any concentration is ranged, which decides what a point with
    /// exactly 10 % unknown is compared with.
    ranged: bool,
}

impl Prune {
    fn bound(&mut self, others: &[Step]) {
        let scale = Percent::SCALE as f64;
        let (mut tox, mut unk) = ((0.0f64, 0.0f64), (0i64, 0i64));
        self.toxicity = vec![tox];
        self.unknown = vec![unk];
        for step in others {
            let adds = step.ends.map(|(_, add)| {
                (
                    add.toxicity - self.rate * (add.total as f64 / scale),
                    add.unknown - self.share * add.total,
                )
            });
            tox.0 += adds[0].0.min(adds[1].0);
            tox.1 += adds[0].0.max(adds[1].0);
            unk.0 += adds[0].1.min(adds[1].1);
            unk.1 += adds[0].1.max(adds[1].1);
            self.toxicity.push(tox);
            self.unknown.push(unk);
        }
    }

    /// Whether no point below this node can widen the span of `scan`.
    fn covers(&self, d: usize, sums: &Sums, scan: &Scan) -> bool {
        let scale = Percent::SCALE as f64;
        let toxicity = self.toxicity_base + sums.toxicity - self.rate * (sums.total as f64 / scale);
        let lowest = toxicity + self.toxicity[d].0 - self.slack;
        let highest = toxicity + self.toxicity[d].1 + self.slack;
        let unknown = self.unknown_base + sums.unknown - self.share * sums.total;
        let (least, most) = (unknown + self.unknown[d].0, unknown + self.unknown[d].1);
        // The numerators of the formula that a point below can be compared with.
        let numerator = |unknown: i64| 100.0 - unknown as f64 / scale;
        let on_plane = self.ranged && most >= self.ten;
        let smallest = if most > self.ten || on_plane {
            numerator(most.max(self.ten))
        } else {
            100.0
        };
        let largest = if least <= self.ten {
            100.0
        } else {
            numerator(least)
        };
        (scan.severe == 0
            || highest * self.limits[scan.severe - 1] * (1.0 + self.margin) < smallest)
            && (scan.mild == 4 || lowest * self.limits[scan.mild] * (1.0 - self.margin) > largest)
    }
}

impl Corners {
    /// `sums` covers every component except the first `d` of `others`.
    /// Stops, returning true, when `leaf` does.
    fn visit<F: FnMut(&mut [i64], Sums, &mut Scan) -> bool>(
        &mut self,
        d: usize,
        sums: Sums,
        scan: &mut Scan,
        leaf: &mut F,
    ) -> bool {
        if sums.total + self.least[d] > self.bounds.1 || sums.total + self.most[d] < self.bounds.0 {
            return false;
        }
        if d == 0 {
            return leaf(&mut self.x, sums, scan);
        }
        // Worth asking only where it saves more than a few points.
        if d > 2
            && let Some(prune) = &self.prune
            && prune.covers(d, &sums, scan)
        {
            return false;
        }
        for end in 0..2 {
            let Step { i, ends } = &self.others[d - 1];
            let (x, add) = ends[end];
            self.x[*i] = x;
            let next = Sums {
                total: sums.total + add.total,
                unknown: sums.unknown + add.unknown,
                toxicity: sums.toxicity + add.toxicity,
            };
            if self.visit(d - 1, next, scan, leaf) {
                return true;
            }
        }
        false
    }
}

/// Most ranged components that are searched. The cost grows with every one:
/// 14 components need about 6 x 10^5 evaluations of the formula.
const MAX_RANGED: usize = 14;

/// The span of categories found so far (index 0 to 3 for categories 1 to 4,
/// 4 for none).
struct Scan {
    severe: usize,
    mild: usize,
    points: usize,
}

impl Scan {
    fn note(&mut self, i: usize) {
        self.severe = self.severe.min(i);
        self.mild = self.mild.max(i);
    }
    /// Whether a point is certain to lie within the span found so far, so that
    /// its category need not be calculated. `margin` is far above the rounding
    /// error of `toxicity`; anything closer to a limit is not ruled out.
    fn covers(&self, numerator: f64, toxicity: f64, margin: f64, limits: &[f64; 4]) -> bool {
        (self.severe == 0 || toxicity * limits[self.severe - 1] * (1.0 + margin) < numerator)
            && (self.mild == 4 || toxicity * limits[self.mild] * (1.0 - margin) > numerator)
    }
    /// Category 1 and "none" were both reached: nothing can widen the span.
    fn saturated(&self) -> bool {
        self.severe == 0 && self.mild == 4
    }
}

/// Acute toxicity (CLP 3.1.3.6) for a mixture whose concentrations may be
/// ranges. Returns the least severe and the most severe result the ranges can
/// reach, from one search.
///
/// The result is not monotone in the concentrations: the numerator of the
/// formula changes from 100 to 100 minus the unknown share when that share
/// passes 10 %. Within each of the two regions the ATE of the mixture is a ratio
/// of linear functions, so its extremes lie at corners. The feasible region is
/// the box of the ranges, cut by two planes: the sum of the concentrations may
/// not exceed 100 % (and is exactly 100 % for a complete mixture), and the
/// unknown share is 10 %. Every corner of that region is evaluated: corners of
/// the box, box edges meeting the 100 % plane, box edges meeting the 10 % plane
/// and box faces meeting both planes.
///
/// Neighbouring points differ in one component, so the sums are updated, not
/// recalculated (`Sums`). A point that these sums place inside the span already
/// found is counted and passed over; the category of any other point comes from
/// the full formula. With `skip` false every point gets the full formula: the
/// result is the same, which the unit test below checks.
///
/// With `count` false the number of points is not wanted (the analysis of a held
/// result reads the categories only), and whole branches that cannot widen the
/// span are left out.
fn acute_pair(
    m: &Mixture,
    route: Route,
    key: &'static str,
    jis: bool,
    skip: bool,
    count: bool,
) -> (Eval, Eval) {
    if let Some(msg) = summation_blocked(m, key) {
        let held = || Eval {
            unsupported: Some(msg.clone()),
            ..Eval::default()
        };
        return (held(), held());
    }
    let mut severe = Eval::default();
    let converted = tables::ate_conversion(route);
    let mut parts = Vec::new();
    for c in &m.components {
        let mut part = Part {
            lo: conc(c, Sel::Lower) as i64,
            hi: conc(c, Sel::Upper) as i64,
            ate: None,
            unknown: false,
        };
        let ate = match (c.ate.get(&route), seen(c, key)) {
            (Some(v), _) => Some(*v),
            (None, Seen::Cats(t)) => {
                let best = severest(t.iter().cloned());
                match best.as_deref() {
                    Some(t @ ("1" | "2" | "3" | "4")) => {
                        t.parse::<usize>().ok().map(|n| converted[n - 1])
                    }
                    Some("5") if jis => Some(tables::ate_conversion_cat5(route)),
                    _ => None,
                }
            }
            // JIS includes the category 5 range in "not classified", so an
            // ingredient published that way without an ATE counts with the
            // category 5 conversion value (NITE-Gmiccs logic Ver.3.1, 3.5.1.6);
            // one published as outside the scope of classification is ignored.
            (None, Seen::NotClassified) if jis => Some(tables::ate_conversion_cat5(route)),
            (None, Seen::NotClassified | Seen::Clear) => None,
            (None, Seen::Unknown) => {
                // Only an unknown ingredient of 1 % or more matters
                // (CLP 3.1.3.6.2.2); a known ATE counts at any concentration
                // (3.1.3.6.1 (a)), so a small, very toxic ingredient is not lost.
                part.unknown = part.hi >= pc("1") as i64;
                None
            }
        };
        part.ate = ate.filter(|v| *v > 0.0 && v.is_finite());
        if part.ate.is_some() {
            severe.contributions.push(contribution(c, "ATE", None));
        }
        parts.push(part);
    }
    let scale = Percent::SCALE as f64;
    let full = Percent::FULL_UNITS as i64;
    let ten = pc("10") as i64;
    let limits = tables::ate_limits(route);
    // Unknown share (percent units): what the listed components do not account
    // for, plus the unknown ingredients.
    let unknown_at = |x: &[i64]| -> i64 {
        let listed: i64 = x.iter().sum();
        let unaccounted = if m.complete {
            0
        } else {
            (full - listed).max(0)
        };
        let ingredients: i64 = parts
            .iter()
            .zip(x)
            .filter(|(p, _)| p.unknown)
            .map(|(_, x)| *x)
            .sum();
        unaccounted + ingredients
    };
    // CLP 3.1.3.6.1 and 3.1.3.6.2.3: unknown ingredients above 10 percent
    // are removed from the numerator.
    let numerator_at = |unknown: i64| {
        if unknown > ten {
            100.0 - unknown as f64 / scale
        } else {
            100.0
        }
    };
    // Index of the category (0 to 3), or 4 for none.
    let category_at = |x: &[i64], numerator: f64| -> usize {
        let sum: f64 = parts
            .iter()
            .zip(x)
            .filter_map(|(p, x)| p.ate.map(|v| (*x as f64 / scale) / v))
            .sum();
        let mix = numerator / sum;
        limits.iter().position(|l| mix <= *l).unwrap_or(4)
    };
    let any = parts.iter().any(|p| p.ate.is_some());
    let ranged: Vec<usize> = (0..parts.len())
        .filter(|i| parts[*i].lo < parts[*i].hi)
        .collect();
    let k = ranged.len();
    let mut mild = Eval::default();
    if any && k > MAX_RANGED {
        let detail = format!(
            "{k} components have a concentration range, more than the {MAX_RANGED} that can be searched; the acute toxicity cannot be bounded"
        );
        severe.missing = Some(detail.clone());
        mild.missing = Some(detail);
        severe.search = Some(Search {
            ranged_components: k,
            points_evaluated: 0,
            limit_reached: true,
            total_limited: false,
        });
    } else if any {
        let total_hi: i64 = parts.iter().map(|p| p.hi).sum();
        // The 100 % plane cuts the search only where the maximum
        // concentrations can add up to more, or where the sum is fixed.
        let limited = m.complete || total_hi > full;
        // How the unknown share changes with each concentration.
        let slope: Vec<i64> = parts
            .iter()
            .map(|p| -i64::from(!m.complete) + i64::from(p.unknown))
            .collect();
        let feasible = |total: i64| total <= full && (!m.complete || total == full);
        let unknown_of = |sums: &Sums| {
            sums.unknown
                + if m.complete {
                    0
                } else {
                    (full - sums.total).max(0)
                }
        };
        // Each of the two ways to add up the terms is within one rounding step
        // per component and operation; this is several times both together.
        let margin = (8 * parts.len() + 64) as f64 * f64::EPSILON;
        let mut scan = Scan {
            severe: 4,
            mild: 0,
            points: 0,
        };
        // A point of the region. At a point on the 10 % plane both numerators
        // are possible, so both are evaluated.
        let visit = |x: &[i64], sums: Sums, both: bool, scan: &mut Scan| {
            if !feasible(sums.total) {
                return;
            }
            scan.points += 1;
            let unknown = unknown_of(&sums);
            let mut note = |numerator: f64| {
                if !(skip && scan.covers(numerator, sums.toxicity, margin, &limits)) {
                    scan.note(category_at(x, numerator));
                }
            };
            // Without a range there is one composition: exactly 10 % unknown is
            // "not more than 10 %", so formula 1 alone applies. With ranges a
            // point on the plane is the limit of compositions above it.
            if k > 0 && (both || unknown == ten) {
                note(100.0);
                note(100.0 - ten as f64 / scale);
            } else {
                note(numerator_at(unknown));
            }
        };
        // Every corner of the ranged components other than `free`, which are
        // left at 0, whose sum lies within `bounds`.
        let steps = |i: usize| Step {
            i,
            ends: [parts[i].lo, parts[i].hi].map(|x| (x, Sums::default().with(&parts[i], x))),
        };
        let mut base: Vec<i64> = parts.iter().map(|p| p.lo).collect();
        for i in &ranged {
            base[*i] = 0;
        }
        let fixed = parts
            .iter()
            .zip(&base)
            .fold(Sums::default(), |s, (p, x)| s.with(p, *x));
        // The most the toxicity sum can be, which the rounding allowance of a
        // bound is proportional to.
        let most_toxicity: f64 = parts
            .iter()
            .filter_map(|p| p.ate.map(|v| (p.hi as f64 / scale) / v))
            .sum();
        // Bounds for the corners of all ranged components but `free`, which is
        // left at 0 or, for the 100 % plane, fills the sum up.
        let prune = |free: Option<usize>| -> Option<Prune> {
            if count || !skip {
                return None;
            }
            let (rate, share, unknown_base) = match free {
                Some(f) => {
                    let share = i64::from(parts[f].unknown);
                    (parts[f].ate.map_or(0.0, |v| 1.0 / v), share, share * full)
                }
                None if m.complete => (0.0, 0, 0),
                None => (0.0, 1, full),
            };
            let toxicity_base = rate * (full as f64 / scale);
            let total: i64 = parts.iter().map(|p| p.hi).sum();
            Some(Prune {
                rate,
                share,
                toxicity_base,
                unknown_base,
                slack: margin
                    * 4.0
                    * (toxicity_base + most_toxicity + rate * (total as f64 / scale)),
                toxicity: Vec::new(),
                unknown: Vec::new(),
                ten,
                limits,
                margin,
                ranged: k > 0,
            })
        };
        #[allow(clippy::too_many_arguments)]
        fn corners<F: FnMut(&mut [i64], Sums, &mut Scan) -> bool>(
            others: Vec<Step>,
            base: &[i64],
            fixed: Sums,
            bounds: (i64, i64),
            mut prune: Option<Prune>,
            scan: &mut Scan,
            mut leaf: F,
        ) -> bool {
            if let Some(prune) = &mut prune {
                prune.bound(&others);
            }
            let (mut least, mut most) = (vec![0], vec![0]);
            for (d, step) in others.iter().enumerate() {
                least.push(least[d] + step.ends[0].0);
                most.push(most[d] + step.ends[1].0);
            }
            let d = others.len();
            let mut walk = Corners {
                others,
                least,
                most,
                bounds,
                x: base.to_vec(),
                prune,
            };
            walk.visit(d, fixed, scan, &mut leaf)
        }
        let corners_except = |free: &[usize]| -> Vec<Step> {
            ranged
                .iter()
                .filter(|i| !free.contains(i))
                .map(|i| steps(*i))
                .collect()
        };
        // The sum of a composition of the region.
        let region = (if m.complete { full } else { 0 }, full);
        'search: {
            // Corners of the box.
            if corners(
                corners_except(&[]),
                &base,
                fixed,
                region,
                prune(None),
                &mut scan,
                |x, sums, scan| {
                    visit(x, sums, false, scan);
                    scan.saturated()
                },
            ) {
                break 'search;
            }
            // Box edges meeting the 100 % plane.
            if limited {
                for f in &ranged {
                    let Part { lo, hi, .. } = parts[*f];
                    if lo > full {
                        continue;
                    }
                    let bounds = ((full - hi).max(0), full - lo);
                    if corners(
                        corners_except(&[*f]),
                        &base,
                        fixed,
                        bounds,
                        prune(Some(*f)),
                        &mut scan,
                        |x, sums, scan| {
                            let v = full - sums.total;
                            x[*f] = v;
                            visit(x, sums.with(&parts[*f], v), false, scan);
                            x[*f] = 0;
                            scan.saturated()
                        },
                    ) {
                        break 'search;
                    }
                }
            }
            // Box edges meeting the 10 % plane: the unknown share is
            // unknown(0) + slope * t for the free component.
            for f in &ranged {
                let Part { lo, hi, .. } = parts[*f];
                if slope[*f] == 0 || lo > full {
                    continue;
                }
                let least = if m.complete { (full - hi).max(0) } else { 0 };
                if corners(
                    corners_except(&[*f]),
                    &base,
                    fixed,
                    (least, full - lo),
                    None,
                    &mut scan,
                    |x, sums, scan| {
                        // The slope is 1 or -1, so this divides by it.
                        let t = (ten - unknown_of(&sums)) * slope[*f];
                        if t >= lo && t <= hi {
                            x[*f] = t;
                            visit(x, sums.with(&parts[*f], t), true, scan);
                            x[*f] = 0;
                        }
                        scan.saturated()
                    },
                ) {
                    break 'search;
                }
            }
            // Box faces meeting both planes: two free components solve
            // a + b = A and slope_a * a + slope_b * b = B.
            if limited {
                for (n, a) in ranged.iter().enumerate() {
                    for b in &ranged[n + 1..] {
                        let slope_gap = slope[*a] - slope[*b];
                        let least = parts[*a].lo + parts[*b].lo;
                        if slope_gap == 0 || least > full {
                            continue;
                        }
                        let bounds = ((full - parts[*a].hi - parts[*b].hi).max(0), full - least);
                        if corners(
                            corners_except(&[*a, *b]),
                            &base,
                            fixed,
                            bounds,
                            None,
                            &mut scan,
                            |x, sums, scan| {
                                let sum_ab = full - sums.total;
                                let (mut num, mut den) =
                                    (ten - unknown_of(&sums) - slope[*b] * sum_ab, slope_gap);
                                if den < 0 {
                                    (num, den) = (-num, -den);
                                }
                                // The solution may lie between two whole units
                                // (one unit is 10^-9 percent): both neighbours
                                // are possible compositions.
                                let (q, r) = (num.div_euclid(den), num.rem_euclid(den));
                                let candidates = [q, q + 1];
                                for va in &candidates[..if r == 0 { 1 } else { 2 }] {
                                    let vb = sum_ab - va;
                                    let inside =
                                        |v: i64, i: usize| v >= parts[i].lo && v <= parts[i].hi;
                                    if inside(*va, *a) && inside(vb, *b) {
                                        x[*a] = *va;
                                        x[*b] = vb;
                                        let sums = sums.with(&parts[*a], *va).with(&parts[*b], vb);
                                        visit(x, sums, true, scan);
                                        x[*a] = 0;
                                        x[*b] = 0;
                                        if scan.saturated() {
                                            return true;
                                        }
                                    }
                                }
                                false
                            },
                        ) {
                            break 'search;
                        }
                    }
                }
            }
        }
        let name = |i: usize| (i < 4).then(|| (i + 1).to_string());
        severe.cat = name(scan.severe);
        mild.cat = name(scan.mild);
        if k > 0 {
            severe.search = Some(Search {
                ranged_components: k,
                points_evaluated: scan.points,
                limit_reached: false,
                total_limited: limited,
            });
        }
        let hi: Vec<i64> = parts.iter().map(|p| p.hi).collect();
        let unknown = unknown_at(&hi);
        if unknown >= pc("1") as i64 {
            severe.limitations.insert(format!(
                "{} percent of the mixture is of unknown acute toxicity for this route",
                unknown as f64 / scale
            ));
        }
    }
    severe.limitations.insert(
        "ATE is a floating-point calculation; concentration ranges are searched at the corners of the feasible region (sum of the concentrations at most 100 %) and where the unknown share is 10 %, not only at the minimum and maximum".into(),
    );
    let unknown = unknown_possible(m, &|c| {
        !c.ate.contains_key(&route) && matches!(seen(c, key), Seen::Unknown)
    });
    severe.unknown = unknown;
    mild.unknown = unknown;
    mild.limitations = severe.limitations.clone();
    mild.search = severe.search;
    (mild, severe)
}

/// Why the concentrations cannot be compared with the limits, which are w/w for
/// solids and liquids and v/v for gases. Nothing is converted.
fn unit_problem(m: &Mixture) -> Option<&'static str> {
    let has = |basis| m.components.iter().any(|c| c.basis == basis);
    let (mass, volume) = (has(Basis::MassPercent), has(Basis::VolumePercent));
    match m.state {
        _ if mass && volume => Some("components mix mass and volume percent"),
        Some(PhysicalState::SolidOrLiquid) if volume => {
            Some("volume percent is stated for a solid or liquid mixture")
        }
        Some(PhysicalState::Gas) if mass => Some("mass percent is stated for a gas mixture"),
        _ => None,
    }
}

pub(crate) fn validate(m: &Mixture) -> Result<(), Error> {
    let mut ids = HashSet::new();
    let (mut total, mut total_max) = (0u128, 0u128);
    for c in &m.components {
        if !ids.insert(&c.id) {
            return Err(Error(format!("duplicate component id: {}", c.id)));
        }
        if c.concentration.min > c.concentration.max {
            return Err(Error(format!("component {}: min exceeds max", c.id)));
        }
        if c.basis == Basis::MolePercent {
            return Err(Error(format!(
                "component {}: mole percent cannot be used with these rules; convert to mass or volume percent first (no implicit conversion)",
                c.id
            )));
        }
        for v in c.ate.values() {
            if !(v.is_finite() && *v > 0.0) {
                return Err(Error(format!("component {}: ATE must be positive", c.id)));
            }
        }
        total += u128::from(c.concentration.min.units());
        total_max += u128::from(c.concentration.max.units());
    }
    if let Some(v) = m.kinematic_viscosity_40c
        && !(v.is_finite() && v >= 0.0)
    {
        return Err(Error(
            "kinematic viscosity must be a non-negative number".into(),
        ));
    }
    // Percentages of different kinds cannot be added up.
    if unit_problem(m).is_some() {
        return Ok(());
    }
    if total > u128::from(Percent::FULL_UNITS) {
        return Err(Error(
            "the minimum concentrations add up to more than 100 percent".into(),
        ));
    }
    if m.complete && total_max < u128::from(Percent::FULL_UNITS) {
        return Err(Error(
            "the maximum concentrations of a complete mixture add up to less than 100 percent; \
             list the remaining ingredients or set complete to false"
                .into(),
        ));
    }
    Ok(())
}

/// Classify a mixture under one rule set.
pub fn classify(mixture: &Mixture, book: RuleBook) -> Result<Report, Error> {
    validate(mixture)?;
    let _reading = Reading::start();
    let jis = matches!(book, RuleBook::Jis);
    let m = mixture;
    let state = m.state;
    let mut outcomes = Vec::new();
    for (route, key) in tables::ROUTES {
        let has_data = m
            .components
            .iter()
            .any(|c| c.ate.contains_key(&route) || !matches!(seen(c, key), Seen::Unknown));
        if has_data {
            outcomes.push(finish_pair(
                key,
                if jis {
                    "JIS Z 7252 3.1.3.6 (additivity formula), Tables 3.5.1 and 3.5.10"
                } else {
                    "Annex I 3.1.3.6 (additivity formula), Tables 3.1.1 and 3.1.2"
                },
                &[
                    if jis {
                        "ATE ≤ category limit (categories 1 to 4)"
                    } else {
                        "ATE ≤ category limit (Table 3.1.1)"
                    },
                    "relevant ingredient: ≥ 1 %",
                ],
                m,
                &|| {
                    acute_pair(
                        m,
                        route,
                        key,
                        jis,
                        true,
                        ONLY.with(|o| o.borrow().is_none()),
                    )
                },
            ));
        }
    }
    outcomes.push(finish(
        "skin_corrosion_irritation",
        "Annex I 3.2.3.3, Tables 3.2.3 and 3.2.4",
        &["Cat. 1: corrosives ≥ 5 % (1A, 1B, 1C by the cumulative sums of the note to the table)", "Cat. 2: corrosives ≥ 1 % and < 5 %, irritants ≥ 10 %, 10 × corrosives + irritants ≥ 10 %", "no additivity: corrosives ≥ 1 %, irritants ≥ 3 %"],
        m,
        &|s| skin(m, s),
    ));
    outcomes.push(finish(
        "serious_eye_damage_irritation",
        "Annex I 3.3.3.3, Tables 3.3.3 and 3.3.4",
        &[
            "Cat. 1: skin corrosives + eye Cat. 1 ≥ 3 %",
            "Cat. 2: ≥ 1 % and < 3 %, eye irritants ≥ 10 %, 10 × corrosives + irritants ≥ 10 %",
            "no additivity: ≥ 1 %, irritants ≥ 3 %",
        ],
        m,
        &|s| eye(m, s),
    ));
    outcomes.push(finish(
        "respiratory_sensitization",
        "Annex I 3.4.3.3, Table 3.4.5",
        &[
            "1A: ≥ 0.1 %",
            "1 or 1B: ≥ 1.0 % (solid/liquid), ≥ 0.2 % (gas)",
        ],
        m,
        &|s| {
            per_component_at(
                m,
                s,
                "respiratory_sensitization",
                &|t| matches!(t, "1" | "1A" | "1B"),
                &|t| {
                    let limit = |solid: &str, gas: &str| match state {
                        Some(PhysicalState::SolidOrLiquid) => Ok(pc(solid)),
                        Some(PhysicalState::Gas) => Ok(pc(gas)),
                        None => Err("the physical state of the mixture is needed"),
                    };
                    match t {
                        "1A" => vec![tier("0.1", "1A")],
                        "1B" => vec![Tier {
                            limit: limit("1.0", "0.2"),
                            cat: "1B",
                        }],
                        "1" => vec![Tier {
                            limit: limit("1.0", "0.2"),
                            cat: "1",
                        }],
                        _ => vec![],
                    }
                },
                pc("0.1"),
            )
        },
    ));
    outcomes.push(finish(
        "skin_sensitization",
        "Annex I 3.4.3.3, Table 3.4.5",
        &["1A: ≥ 0.1 %", "1 or 1B: ≥ 1.0 %"],
        m,
        &|s| {
            per_component_at(
                m,
                s,
                "skin_sensitization",
                &|t| matches!(t, "1" | "1A" | "1B"),
                &|t| match t {
                    "1A" => vec![tier("0.1", "1A")],
                    "1B" => vec![tier("1.0", "1B")],
                    "1" => vec![tier("1.0", "1")],
                    _ => vec![],
                },
                pc("0.1"),
            )
        },
    ));
    let cmr = |t: &str, strong: &str, weak: &str| match t {
        "1A" => vec![tier(strong, "1A")],
        "1B" => vec![tier(strong, "1B")],
        "1" => vec![tier(strong, "1")],
        "2" => vec![tier(weak, "2")],
        _ => vec![],
    };
    let cmr_ok = |t: &str| matches!(t, "1" | "1A" | "1B" | "2");
    outcomes.push(finish(
        "germ_cell_mutagenicity",
        "Annex I 3.5.3.1, Table 3.5.2",
        &["1A, 1B: ≥ 0.1 %", "2: ≥ 1.0 %"],
        m,
        &|s| {
            let tiers = |t: &str| cmr(t, "0.1", "1.0");
            per_component_at(m, s, "germ_cell_mutagenicity", &cmr_ok, &tiers, pc("0.1"))
        },
    ));
    outcomes.push(finish(
        "carcinogenicity",
        "Annex I 3.6.3.1, Table 3.6.2",
        &["1A, 1B: ≥ 0.1 %", "2: ≥ 1.0 %"],
        m,
        &|s| {
            let tiers = |t: &str| cmr(t, "0.1", "1.0");
            per_component_at(m, s, "carcinogenicity", &cmr_ok, &tiers, pc("0.1"))
        },
    ));
    let mut repro = finish(
        "reproductive_toxicity",
        "Annex I 3.7.3.1, Table 3.7.2",
        &["1A, 1B: ≥ 0.3 %", "2: ≥ 3.0 %"],
        m,
        &|s| {
            let tiers = |t: &str| cmr(t, "0.3", "3.0");
            per_component_at(m, s, "reproductive_toxicity", &cmr_ok, &tiers, pc("0.3"))
        },
    );
    repro
        .limitations
        .insert("the additional category for effects on or via lactation is the separate outcome `lactation`".into());
    outcomes.push(repro);
    for (key, rule, table) in [
        ("stot_single", "Annex I 3.8.3.4, Table 3.8.3", "3.8.3"),
        ("stot_repeated", "Annex I 3.9.3.4, Table 3.9.4", "3.9.4"),
    ] {
        let mut o = finish(
            key,
            rule,
            &[
                "Cat. 1 ingredient: ≥ 10 % gives Cat. 1, ≥ 1.0 % and < 10 % gives Cat. 2",
                "Cat. 2 ingredient: ≥ 10 % gives Cat. 2",
            ],
            m,
            &|s| {
                per_component(m, s, key, &|t| matches!(t, "1" | "2"), &|t| match t {
                    "1" => vec![tier("10", "1"), tier("1.0", "2")],
                    "2" => vec![tier("10", "2")],
                    _ => vec![],
                })
            },
        );
        o.limitations.insert(format!(
            "Table {table}: category 3 (respiratory irritation, narcotic effects) is not evaluated"
        ));
        outcomes.push(o);
    }
    outcomes.push(finish(
        "aspiration_hazard",
        "Annex I 3.10.3.3.1",
        &["Cat. 1 ingredients ≥ 10 % and kinematic viscosity ≤ 20.5 mm²/s at 40 °C"],
        m,
        &|s| aspiration(m, s),
    ));
    outcomes.push(finish(
        "aquatic_acute",
        if jis {
            "JIS Z 7252 4.1.3.5.5.3, Table 4.4.18"
        } else {
            "Annex I 4.1.3.5.5.3, Table 4.1.1"
        },
        if jis {
            &[
                "Acute 1 × M ≥ 25 %",
                "10 × (M × Acute 1) + Acute 2 ≥ 25 %",
                "100 × (M × Acute 1) + 10 × Acute 2 + Acute 3 ≥ 25 %",
            ]
        } else {
            &["Acute 1 × M ≥ 25 %"]
        },
        m,
        &|s| aquatic_acute(m, s, jis),
    ));
    outcomes.push(finish(
        "aquatic_chronic",
        "Annex I 4.1.3.5.5.4, Table 4.1.2",
        &[
            "Chronic 1 × M ≥ 25 %",
            "10 × (M × Chronic 1) + Chronic 2 ≥ 25 %",
            "100 × (M × Chronic 1) + 10 × Chronic 2 + Chronic 3 ≥ 25 %",
            "Chronic 1 + 2 + 3 + 4 ≥ 25 %",
        ],
        m,
        &|s| aquatic_chronic(m, s),
    ));

    let mut not_evaluated: Vec<String> = Vec::new();
    if jis {
        not_evaluated.push(
            "lactation, ozone layer, endocrine disruption, PBT/vPvB and PMT/vPvM: CLP-only classes, not evaluated under the JIS rule book".into(),
        );
    } else {
        // Classes with a single generic limit; evaluated only where an
        // ingredient states a classification for them.
        let one = |t: &str, limit: &'static str| match t {
            "1" => vec![tier(limit, "1")],
            "classified" => vec![tier(limit, "classified")],
            _ => vec![],
        };
        let two_level = |t: &str, strong: &'static str, weak: &'static str| match t {
            "1" => vec![tier(strong, "1")],
            "2" => vec![tier(weak, "2")],
            _ => vec![],
        };
        type Rule = (&'static str, &'static str, &'static [&'static str], u8);
        let rules: [Rule; 7] = [
            (
                "ozone_layer",
                "Annex I 5.1.3.1, Table 5.1",
                &["Cat. 1 ingredient: ≥ 0.1 %"],
                0,
            ),
            (
                "lactation",
                "Annex I 3.7.3.1.2, Table 3.7.2",
                &["effects on or via lactation: ≥ 0.3 %"],
                1,
            ),
            (
                "endocrine_disruption_human",
                "Annex I 3.11.3.1.1, Table 3.11.2",
                &["Cat. 1: ≥ 0.1 %", "Cat. 2: ≥ 1 %"],
                2,
            ),
            (
                "endocrine_disruption_environment",
                "Annex I 4.2.3.1.1, Table 4.2.2",
                &["Cat. 1: ≥ 0.1 %", "Cat. 2: ≥ 1 %"],
                2,
            ),
            (
                "pbt",
                "Annex I 4.3.3.1",
                &["PBT ingredient: ≥ 0.1 % (w/w)"],
                3,
            ),
            (
                "vpvb",
                "Annex I 4.3.3.1",
                &["vPvB ingredient: ≥ 0.1 % (w/w)"],
                3,
            ),
            (
                "pmt",
                "Annex I 4.4.3.1",
                &["PMT ingredient: ≥ 0.1 % (w/w)"],
                3,
            ),
        ];
        let mut all = rules.to_vec();
        all.push((
            "vpvm",
            "Annex I 4.4.3.1",
            &["vPvM ingredient: ≥ 0.1 % (w/w)"],
            3,
        ));
        for (key, rule, cutoffs, kind) in all {
            let stated = m
                .components
                .iter()
                .any(|c| !matches!(seen(c, key), Seen::Unknown));
            if !stated {
                not_evaluated.push(format!("{key}: no ingredient states a classification"));
                continue;
            }
            let mut o = finish(key, rule, cutoffs, m, &|s| {
                per_component_at(
                    m,
                    s,
                    key,
                    &|t| match kind {
                        0 => t == "1",
                        1 | 3 => t == "classified",
                        _ => matches!(t, "1" | "2"),
                    },
                    &|t| match kind {
                        0 => one(t, "0.1"),
                        1 => one(t, "0.3"),
                        2 => two_level(t, "0.1", "1.0"),
                        _ => one(t, "0.1"),
                    },
                    pc("0.1"),
                )
            });
            if matches!(key, "pbt" | "vpvb" | "pmt" | "vpvm") {
                o.limitations.insert(
                    "applies to mixtures placed on the market from 1 May 2026; earlier ones from 1 May 2028".into(),
                );
            }
            outcomes.push(o);
        }
    }

    let mut limitations = BTreeSet::new();
    limitations.insert(format!("rule book: {}", if jis { BOOK_JIS } else { BOOK }));
    if jis {
        limitations.insert("JIS rule book: generic concentration limits as in the JIS tables; the stricter 0.1 % relevant-ingredient thresholds that NITE-Gmiccs applies to some endpoints are not used".into());
        limitations.insert("JIS rule book: acute-toxicity category 5 and skin category 3 are not adopted; an ingredient published as not classified counts in the acute toxicity sum with the category 5 conversion value".into());
    }
    limitations.insert("ingredient categories are taken as published; their source, edition and conditions are not checked".into());
    if let Some(problem) = unit_problem(m) {
        for o in &mut outcomes {
            o.verdict = Verdict::Undetermined {
                reason: Reason::UnsupportedInput,
                detail: format!("{problem}; convert with the densities first"),
                at_lower: None,
                at_upper: None,
            };
            o.contributions.clear();
        }
    } else if m.state.is_none() && m.components.iter().any(|c| c.basis == Basis::VolumePercent) {
        limitations.insert(
            "volume percent with no physical state stated; the rules take it to be a gas mixture"
                .into(),
        );
    }
    Ok(Report {
        mixture_id: m.id.clone(),
        rule_book: book,
        outcomes,
        requires_testing: tables::PHYSICAL.iter().map(|s| (*s).into()).collect(),
        not_evaluated,
        limitations,
    })
}

/// As [`classify`], and for every result held because the concentration ranges
/// reach different results, say which ingredient settles it and where the result
/// changes (`Outcome::resolution`). Costs further classifications, so it is a
/// separate call.
pub fn classify_explained(mixture: &Mixture, book: RuleBook) -> Result<Report, Error> {
    // Held across the re-classifications, which read the same strings.
    let _reading = Reading::start();
    let mut report = classify(mixture, book)?;
    for o in &mut report.outcomes {
        o.resolution = crate::resolve::resolve(mixture, book, o);
    }
    Ok(report)
}

/// JSON in, JSON out; the same schema in Rust, Python, the command line and
/// JavaScript.
pub fn classify_json(mixture_json: &str, book: RuleBook) -> Result<String, Error> {
    let m: Mixture = serde_json::from_str(mixture_json).map_err(|e| Error(e.to_string()))?;
    let report = classify(&m, book)?;
    serde_json::to_string(&report).map_err(|e| Error(e.to_string()))
}

/// [`classify_json`] with the resolution of [`classify_explained`].
pub fn classify_explained_json(mixture_json: &str, book: RuleBook) -> Result<String, Error> {
    let m: Mixture = serde_json::from_str(mixture_json).map_err(|e| Error(e.to_string()))?;
    let report = classify_explained(&m, book)?;
    serde_json::to_string(&report).map_err(|e| Error(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    /// Ranges, fixed values, unknown ingredients and ATEs that sit exactly on a
    /// category limit, from a fixed sequence.
    fn mixture(seed: u64) -> Mixture {
        let mut state = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        let mut next = |n: u64| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state % n
        };
        let n = 1 + next(8);
        let complete = next(2) == 0;
        let same = [5.0, 50.0, 300.0, 2000.0][next(4) as usize];
        let tie = next(4) == 0;
        let components: Vec<Value> = (0..n)
            .map(|i| {
                let lo = next(100 / n + 1);
                let hi = if next(4) == 0 {
                    lo
                } else {
                    lo + next(101 - lo)
                };
                let any = [0.5, 5.0, 37.3, 300.0, 1999.0, 2000.0, 9000.0][next(7) as usize];
                let ate = match next(5) {
                    0 => json!({}),
                    _ if tie => json!({"oral": same}),
                    _ => json!({"oral": any}),
                };
                json!({"id": format!("c{i}"),
                       "concentration": {"min": lo.to_string(), "max": hi.to_string()},
                       "basis": "mass_percent", "classifications": {}, "ate": ate})
            })
            .collect();
        serde_json::from_value(json!({"id": "m", "complete": complete, "components": components}))
            .unwrap()
    }

    /// The verdict without the wording, which states the number of points.
    fn without_count(mut v: Verdict) -> Verdict {
        if let Verdict::Undetermined { detail, .. } = &mut v {
            detail.clear();
        }
        v
    }

    #[test]
    fn one_endpoint_alone_gives_the_same_outcome() {
        for m in (0..200).map(mixture).filter(|m| validate(m).is_ok()) {
            let full = classify(&m, RuleBook::Clp).unwrap();
            for o in &full.outcomes {
                let one = classify_endpoint(&m, RuleBook::Clp, &o.endpoint)
                    .unwrap()
                    .unwrap();
                assert_eq!(
                    without_count(one.verdict),
                    without_count(o.verdict.clone()),
                    "{}",
                    o.endpoint
                );
            }
        }
    }

    #[test]
    fn passing_over_points_changes_nothing() {
        let mut spans = BTreeSet::new();
        for m in (0..3000).map(mixture).filter(|m| validate(m).is_ok()) {
            let run = |skip| {
                let (mild, severe) =
                    acute_pair(&m, Route::Oral, "acute_toxicity_oral", false, skip, true);
                let search = severe.search.as_ref().map(|s| s.points_evaluated);
                (mild.cat, severe.cat, search)
            };
            let (fast, full) = (run(true), run(false));
            assert_eq!(fast, full, "{m:?}");
            spans.insert((fast.0, fast.1));
        }
        // The sample reaches decided and straddling results of many kinds.
        assert!(spans.len() >= 10, "{spans:?}");
    }

    #[test]
    fn leaving_out_branches_changes_no_category() {
        let mixtures = (0..3000).map(mixture).chain((0..600).map(wide));
        for m in mixtures.filter(|m| validate(m).is_ok()) {
            let run = |count| {
                let (mild, severe) =
                    acute_pair(&m, Route::Oral, "acute_toxicity_oral", false, true, count);
                (mild.cat, severe.cat)
            };
            assert_eq!(run(false), run(true), "{m:?}");
        }
    }

    /// Up to twelve narrow ranges, so that many branches can be left out.
    fn wide(seed: u64) -> Mixture {
        let mut state = seed.wrapping_mul(0x2545_F491_4F6C_DD1D) | 1;
        let mut next = |n: u64| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state % n
        };
        let n = 6 + next(7);
        let complete = next(2) == 0;
        let components: Vec<Value> = (0..n)
            .map(|i| {
                let lo = next(100 / n + 1);
                let hi = lo + next(12);
                let any = [5.0, 37.3, 300.0, 1999.0, 2000.0, 2001.0, 9000.0][next(7) as usize];
                let ate = match next(6) {
                    0 => json!({}),
                    _ => json!({"oral": any}),
                };
                json!({"id": format!("c{i}"),
                       "concentration": {"min": lo.to_string(), "max": hi.to_string()},
                       "basis": "mass_percent", "classifications": {}, "ate": ate})
            })
            .collect();
        serde_json::from_value(json!({"id": "m", "complete": complete, "components": components}))
            .unwrap()
    }
}
