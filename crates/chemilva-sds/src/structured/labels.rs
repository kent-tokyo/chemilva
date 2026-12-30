//! Section 2 label elements against the declared categories.
//!
//! The elements come from [`chemilva_ghs::label_elements`]. Nothing is derived into the document: only warnings are produced.
use super::HazardSummary;
use crate::{Severity::Warning, ValidationReport};
use chemilva_ghs::label_elements;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Signal {
    None,
    Warning,
    Danger,
}

fn signal_of(signal: Option<chemilva_ghs::Signal>) -> Signal {
    match signal {
        Some(chemilva_ghs::Signal::Danger) => Signal::Danger,
        Some(chemilva_ghs::Signal::Warning) => Signal::Warning,
        None => Signal::None,
    }
}

/// Pictograms that the label may leave out because a more severe one is shown
/// (CLP Article 26).
fn superseded(pictogram: &str, endpoint: &str, shown: &BTreeSet<&str>) -> bool {
    match pictogram {
        "GHS02" | "GHS03" => shown.contains("GHS01"),
        "GHS04" => shown.contains("GHS02") || shown.contains("GHS06"),
        "GHS07" => {
            let irritation = matches!(
                endpoint,
                "skin_corrosion_irritation" | "serious_eye_damage_irritation"
            );
            shown.contains("GHS06")
                || (irritation && shown.contains("GHS05"))
                || ((irritation || endpoint == "skin_sensitization") && shown.contains("GHS08"))
        }
        _ => false,
    }
}

pub(super) fn check(
    h: &HazardSummary,
    classes: &BTreeMap<&'static str, BTreeSet<String>>,
    r: &mut ValidationReport,
) {
    let stated: Vec<&str> = h
        .hazard_statements
        .iter()
        .flat_map(|c| c.split('+'))
        .collect();
    let shown: BTreeSet<&str> = h.pictograms.iter().map(String::as_str).collect();
    let mut required = Signal::None;
    let mut all_known = true;
    for (&endpoint, categories) in classes {
        let mut allowed = Vec::new();
        let mut known = !categories.is_empty();
        for category in categories {
            let Some(l) = label_elements(endpoint, category) else {
                all_known = false;
                known = false;
                continue;
            };
            allowed.extend_from_slice(l.codes);
            allowed.extend(l.also);
            required = required.max(signal_of(l.signal));
            let has_code = stated
                .iter()
                .any(|s| l.codes.iter().any(|c| s.starts_with(c)));
            if !stated.is_empty() && !has_code {
                let message = format!(
                    "{endpoint} category {category} is declared but section 2 lists no {}",
                    l.codes.join(" or ")
                );
                let path = "ghs.summary.hazard_statements";
                r.add(Warning, "statement_missing", path, &message);
            }
            for &p in l.pictograms {
                // Type B needs both the exploding bomb and the flame.
                let needed = category == "type B" || !superseded(p, endpoint, &shown);
                if !shown.is_empty() && !shown.contains(p) && needed {
                    let message = format!("{endpoint} category {category} is shown with {p}");
                    let path = "ghs.summary.pictograms";
                    r.add(Warning, "pictogram_missing", path, &message);
                }
            }
        }
        if known {
            unexpected(endpoint, &stated, &allowed, r);
        }
    }
    signal_word(h, required, all_known, r);
}

/// Statements of a classified endpoint that none of its categories carries.
fn unexpected(endpoint: &str, stated: &[&str], allowed: &[&str], r: &mut ValidationReport) {
    let categories = [
        "1",
        "1A",
        "1B",
        "1C",
        "2",
        "2A",
        "2B",
        "3",
        "4",
        "5",
        "1.1",
        "1.2",
        "1.3",
        "1.4",
        "1.5",
        "lactation",
        "unstable",
        "type A",
        "type B",
        "type C",
        "type D",
        "type E",
        "type F",
    ];
    let of_endpoint: BTreeSet<&str> = categories
        .iter()
        .filter_map(|c| label_elements(endpoint, c))
        // The first code is the endpoint's own; later ones are borrowed.
        .filter_map(|l| {
            if endpoint == "serious_eye_damage_irritation" {
                l.codes.first().map(std::slice::from_ref)
            } else {
                Some(l.codes)
            }
        })
        .flatten()
        .copied()
        .collect();
    for code in stated {
        let belongs = of_endpoint.iter().any(|c| code.starts_with(c));
        if belongs && !allowed.iter().any(|c| code.starts_with(c)) {
            let message = format!("{code} does not match the declared {endpoint} category");
            let path = "ghs.summary.hazard_statements";
            r.add(Warning, "statement_category_mismatch", path, &message);
        }
    }
}

fn signal_word(h: &HazardSummary, required: Signal, all_known: bool, r: &mut ValidationReport) {
    let stated = match h.signal_word.as_deref() {
        Some("危険" | "Danger") => Signal::Danger,
        Some("警告" | "Warning") => Signal::Warning,
        _ => return,
    };
    // With an unreadable category only a too weak word can be established.
    if stated < required || (all_known && required != Signal::None && stated > required) {
        let message = "the signal word does not match the declared categories";
        let path = "ghs.summary.signal_word";
        r.add(Warning, "signal_word_mismatch", path, message);
    }
}
