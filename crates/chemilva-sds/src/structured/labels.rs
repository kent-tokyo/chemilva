//! Section 2 label elements against the declared categories.
//!
//! Hazard statement codes and signal words follow the label element tables of
//! Regulation (EC) No 1272/2008 (CLP), Annex I, as published in 2008. Entries
//! for categories that CLP does not adopt (acute 5, skin 3, eye 2A/2B,
//! aspiration 2, flammable liquid 4, aquatic acute 2 and 3) follow UN GHS.
//! Nothing is derived into the document: only warnings are produced.
use super::HazardSummary;
use crate::{Severity::Warning, ValidationReport};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Signal {
    None,
    Warning,
    Danger,
}

struct Label {
    /// Any one of these satisfies the category.
    codes: &'static [&'static str],
    signal: Signal,
    pictogram: Option<&'static str>,
}

const fn entry(
    codes: &'static [&'static str],
    signal: Signal,
    pictogram: Option<&'static str>,
) -> Label {
    Label {
        codes,
        signal,
        pictogram,
    }
}

fn label(endpoint: &str, category: &str) -> Option<Label> {
    use Signal::{Danger as D, None as N, Warning as W};
    const P1: Option<&str> = Some("GHS01");
    const P2: Option<&str> = Some("GHS02");
    const P3: Option<&str> = Some("GHS03");
    const P4: Option<&str> = Some("GHS04");
    const P5: Option<&str> = Some("GHS05");
    const P6: Option<&str> = Some("GHS06");
    const P7: Option<&str> = Some("GHS07");
    const P8: Option<&str> = Some("GHS08");
    const P9: Option<&str> = Some("GHS09");
    let found = match (endpoint, category) {
        ("explosives", "1.1") => entry(&["H201"], D, P1),
        ("explosives", "1.2") => entry(&["H202"], D, P1),
        ("explosives", "1.3") => entry(&["H203"], D, P1),
        ("explosives", "1.4") => entry(&["H204"], W, P1),
        ("flammable_gas", "1" | "1A") => entry(&["H220"], D, P2),
        ("flammable_gas", "2") => entry(&["H221"], W, None),
        ("aerosol", "1") => entry(&["H222"], D, P2),
        ("aerosol", "2") => entry(&["H223"], W, P2),
        ("oxidizing_gas", "1") => entry(&["H270"], D, P3),
        ("flammable_liquid", "1") => entry(&["H224"], D, P2),
        ("flammable_liquid", "2") => entry(&["H225"], D, P2),
        ("flammable_liquid", "3") => entry(&["H226"], W, P2),
        ("flammable_liquid", "4") => entry(&["H227"], W, None),
        ("flammable_solid", "1") => entry(&["H228"], D, P2),
        ("flammable_solid", "2") => entry(&["H228"], W, P2),
        ("self_reactive" | "organic_peroxide", "type A") => entry(&["H240"], D, P1),
        ("self_reactive" | "organic_peroxide", "type B") => entry(&["H241"], D, P1),
        ("self_reactive" | "organic_peroxide", "type C" | "type D") => entry(&["H242"], D, P2),
        ("self_reactive" | "organic_peroxide", "type E" | "type F") => entry(&["H242"], W, P2),
        ("pyrophoric_liquid" | "pyrophoric_solid", "1") => entry(&["H250"], D, P2),
        ("self_heating", "1") => entry(&["H251"], D, P2),
        ("self_heating", "2") => entry(&["H252"], W, P2),
        ("water_reactive", "1") => entry(&["H260"], D, P2),
        ("water_reactive", "2") => entry(&["H261"], D, P2),
        ("water_reactive", "3") => entry(&["H261"], W, P2),
        ("oxidizing_liquid" | "oxidizing_solid", "1") => entry(&["H271"], D, P3),
        ("oxidizing_liquid" | "oxidizing_solid", "2") => entry(&["H272"], D, P3),
        ("oxidizing_liquid" | "oxidizing_solid", "3") => entry(&["H272"], W, P3),
        ("gas_under_pressure", _) => entry(&["H280", "H281"], W, P4),
        ("metal_corrosive", "1") => entry(&["H290"], W, P5),
        ("acute_toxicity_oral", "1" | "2") => entry(&["H300"], D, P6),
        ("acute_toxicity_oral", "3") => entry(&["H301"], D, P6),
        ("acute_toxicity_oral", "4") => entry(&["H302"], W, P7),
        ("acute_toxicity_oral", "5") => entry(&["H303"], W, None),
        ("acute_toxicity_dermal", "1" | "2") => entry(&["H310"], D, P6),
        ("acute_toxicity_dermal", "3") => entry(&["H311"], D, P6),
        ("acute_toxicity_dermal", "4") => entry(&["H312"], W, P7),
        ("acute_toxicity_dermal", "5") => entry(&["H313"], W, None),
        (e, "1" | "2") if e.starts_with("acute_toxicity_inhalation") => entry(&["H330"], D, P6),
        (e, "3") if e.starts_with("acute_toxicity_inhalation") => entry(&["H331"], D, P6),
        (e, "4") if e.starts_with("acute_toxicity_inhalation") => entry(&["H332"], W, P7),
        (e, "5") if e.starts_with("acute_toxicity_inhalation") => entry(&["H333"], W, None),
        ("skin_corrosion_irritation", "1" | "1A" | "1B" | "1C") => entry(&["H314"], D, P5),
        ("skin_corrosion_irritation", "2") => entry(&["H315"], W, P7),
        ("skin_corrosion_irritation", "3") => entry(&["H316"], W, None),
        // Skin category 1 covers eye damage, so H314 also satisfies it.
        ("serious_eye_damage_irritation", "1") => entry(&["H318", "H314"], D, P5),
        ("serious_eye_damage_irritation", "2" | "2A") => entry(&["H319"], W, P7),
        ("serious_eye_damage_irritation", "2B") => entry(&["H320"], W, None),
        ("respiratory_sensitization", "1" | "1A" | "1B") => entry(&["H334"], D, P8),
        ("skin_sensitization", "1" | "1A" | "1B") => entry(&["H317"], W, P7),
        ("germ_cell_mutagenicity", "1" | "1A" | "1B") => entry(&["H340"], D, P8),
        ("germ_cell_mutagenicity", "2") => entry(&["H341"], W, P8),
        ("carcinogenicity", "1" | "1A" | "1B") => entry(&["H350"], D, P8),
        ("carcinogenicity", "2") => entry(&["H351"], W, P8),
        ("reproductive_toxicity", "1" | "1A" | "1B") => entry(&["H360"], D, P8),
        ("reproductive_toxicity", "2") => entry(&["H361"], W, P8),
        ("stot_single", "1") => entry(&["H370"], D, P8),
        ("stot_single", "2") => entry(&["H371"], W, P8),
        ("stot_single", "3") => entry(&["H335", "H336"], W, P7),
        ("stot_repeated", "1") => entry(&["H372"], D, P8),
        ("stot_repeated", "2") => entry(&["H373"], W, P8),
        ("aspiration_hazard", "1") => entry(&["H304"], D, P8),
        ("aspiration_hazard", "2") => entry(&["H305"], W, P8),
        ("aquatic_acute", "1") => entry(&["H400"], W, P9),
        ("aquatic_acute", "2") => entry(&["H401"], N, None),
        ("aquatic_acute", "3") => entry(&["H402"], N, None),
        ("aquatic_chronic", "1") => entry(&["H410"], W, P9),
        ("aquatic_chronic", "2") => entry(&["H411"], N, P9),
        ("aquatic_chronic", "3") => entry(&["H412"], N, None),
        ("aquatic_chronic", "4") => entry(&["H413"], N, None),
        _ => return None,
    };
    Some(found)
}

/// Pictograms that the label may leave out because a more severe one is shown
/// (CLP Article 26).
fn superseded(pictogram: &str, endpoint: &str, shown: &BTreeSet<&str>) -> bool {
    match pictogram {
        "GHS02" | "GHS03" => shown.contains("GHS01"),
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
            let Some(l) = label(endpoint, category) else {
                all_known = false;
                known = false;
                continue;
            };
            allowed.extend_from_slice(l.codes);
            required = required.max(l.signal);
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
            if let Some(p) = l.pictogram
                && !shown.is_empty()
                && !shown.contains(p)
                && !superseded(p, endpoint, &shown)
            {
                let message = format!("{endpoint} category {category} is shown with {p}");
                let path = "ghs.summary.pictograms";
                r.add(Warning, "pictogram_missing", path, &message);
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
        "1", "1A", "1B", "1C", "2", "2A", "2B", "3", "4", "5", "1.1", "1.2", "1.3", "1.4",
        "type A", "type B", "type C", "type D", "type E", "type F",
    ];
    let of_endpoint: BTreeSet<&str> = categories
        .iter()
        .filter_map(|c| label(endpoint, c))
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
