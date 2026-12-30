//! Label elements of declared GHS categories: which signal word, pictograms and
//! hazard statements go on a label, with the published wording in each
//! language. Nothing is classified here, no precautionary statement is chosen
//! and nothing is translated: what cannot be decided is listed for review.
//!
//! The elements follow the label element tables of Regulation (EC) No
//! 1272/2008 (CLP), Annex I, consolidated 2025-09-01. Categories that CLP does
//! not adopt (acute 5, skin 3, eye 2A/2B, aspiration 2, flammable liquid 4,
//! aquatic acute 2 and 3) follow UN GHS.

use crate::{Error, Signal, endpoint_key, has_blank, signal_word, statement, statement_languages};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// What one category puts on a label.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct LabelElements {
    /// Hazard statement codes of the category. The first is its own. Where
    /// [`Self::choose`] is set, the author picks among them.
    pub codes: &'static [&'static str],
    pub choose: bool,
    /// A statement that is added to the one above (H229 on aerosols).
    pub also: Option<&'static str>,
    pub signal: Option<Signal>,
    pub pictograms: &'static [&'static str],
}

const fn entry(
    codes: &'static [&'static str],
    signal: Option<Signal>,
    pictograms: &'static [&'static str],
) -> LabelElements {
    LabelElements {
        codes,
        choose: false,
        also: None,
        signal,
        pictograms,
    }
}

/// The label elements of a category of an endpoint key (see [`endpoint_key`]),
/// for example `("flammable_liquid", "2")`. `None` if the category has none or
/// is not known.
pub fn label_elements(endpoint: &str, category: &str) -> Option<LabelElements> {
    const D: Option<Signal> = Some(Signal::Danger);
    const W: Option<Signal> = Some(Signal::Warning);
    const N: Option<Signal> = None;
    const G1: &[&str] = &["GHS01"];
    const G12: &[&str] = &["GHS01", "GHS02"];
    const G2: &[&str] = &["GHS02"];
    const G3: &[&str] = &["GHS03"];
    const G4: &[&str] = &["GHS04"];
    const G5: &[&str] = &["GHS05"];
    const G6: &[&str] = &["GHS06"];
    const G7: &[&str] = &["GHS07"];
    const G8: &[&str] = &["GHS08"];
    const G9: &[&str] = &["GHS09"];
    let choose = |mut e: LabelElements| {
        e.choose = true;
        e
    };
    let aerosol = |mut e: LabelElements| {
        e.also = Some("H229");
        e
    };
    let inhalation = endpoint.starts_with("acute_toxicity_inhalation");
    Some(match (endpoint, category) {
        ("explosives", "unstable") => entry(&["H200"], D, G1),
        ("explosives", "1.1") => entry(&["H201"], D, G1),
        ("explosives", "1.2") => entry(&["H202"], D, G1),
        ("explosives", "1.3") => entry(&["H203"], D, G1),
        ("explosives", "1.4") => entry(&["H204"], W, G1),
        ("explosives", "1.5") => entry(&["H205"], D, &[]),
        ("desensitized_explosive", "1") => entry(&["H206"], D, G2),
        ("desensitized_explosive", "2") => entry(&["H207"], D, G2),
        ("desensitized_explosive", "3") => entry(&["H207"], W, G2),
        ("desensitized_explosive", "4") => entry(&["H208"], W, G2),
        ("flammable_gas", "1" | "1A") => entry(&["H220"], D, G2),
        ("flammable_gas", "1B") => entry(&["H221"], D, G2),
        ("flammable_gas", "2") => entry(&["H221"], W, &[]),
        ("aerosol", "1") => aerosol(entry(&["H222"], D, G2)),
        ("aerosol", "2") => aerosol(entry(&["H223"], W, G2)),
        ("aerosol", "3") => entry(&["H229"], W, &[]),
        ("oxidizing_gas", "1") => entry(&["H270"], D, G3),
        ("flammable_liquid", "1") => entry(&["H224"], D, G2),
        ("flammable_liquid", "2") => entry(&["H225"], D, G2),
        ("flammable_liquid", "3") => entry(&["H226"], W, G2),
        ("flammable_liquid", "4") => entry(&["H227"], W, &[]),
        ("flammable_solid", "1") => entry(&["H228"], D, G2),
        ("flammable_solid", "2") => entry(&["H228"], W, G2),
        ("self_reactive" | "organic_peroxide", "type A") => entry(&["H240"], D, G1),
        ("self_reactive" | "organic_peroxide", "type B") => entry(&["H241"], D, G12),
        ("self_reactive" | "organic_peroxide", "type C" | "type D") => entry(&["H242"], D, G2),
        ("self_reactive" | "organic_peroxide", "type E" | "type F") => entry(&["H242"], W, G2),
        ("pyrophoric_liquid" | "pyrophoric_solid", "1") => entry(&["H250"], D, G2),
        ("self_heating", "1") => entry(&["H251"], D, G2),
        ("self_heating", "2") => entry(&["H252"], W, G2),
        ("water_reactive", "1") => entry(&["H260"], D, G2),
        ("water_reactive", "2") => entry(&["H261"], D, G2),
        ("water_reactive", "3") => entry(&["H261"], W, G2),
        ("oxidizing_liquid" | "oxidizing_solid", "1") => entry(&["H271"], D, G3),
        ("oxidizing_liquid" | "oxidizing_solid", "2") => entry(&["H272"], D, G3),
        ("oxidizing_liquid" | "oxidizing_solid", "3") => entry(&["H272"], W, G3),
        // The statement depends on whether the gas is refrigerated.
        ("gas_under_pressure", _) => choose(entry(&["H280", "H281"], W, G4)),
        ("metal_corrosive", "1") => entry(&["H290"], W, G5),
        ("acute_toxicity_oral", "1" | "2") => entry(&["H300"], D, G6),
        ("acute_toxicity_oral", "3") => entry(&["H301"], D, G6),
        ("acute_toxicity_oral", "4") => entry(&["H302"], W, G7),
        ("acute_toxicity_oral", "5") => entry(&["H303"], W, &[]),
        ("acute_toxicity_dermal", "1" | "2") => entry(&["H310"], D, G6),
        ("acute_toxicity_dermal", "3") => entry(&["H311"], D, G6),
        ("acute_toxicity_dermal", "4") => entry(&["H312"], W, G7),
        ("acute_toxicity_dermal", "5") => entry(&["H313"], W, &[]),
        (_, "1" | "2") if inhalation => entry(&["H330"], D, G6),
        (_, "3") if inhalation => entry(&["H331"], D, G6),
        (_, "4") if inhalation => entry(&["H332"], W, G7),
        (_, "5") if inhalation => entry(&["H333"], W, &[]),
        ("skin_corrosion_irritation", "1" | "1A" | "1B" | "1C") => entry(&["H314"], D, G5),
        ("skin_corrosion_irritation", "2") => entry(&["H315"], W, G7),
        ("skin_corrosion_irritation", "3") => entry(&["H316"], W, &[]),
        // Skin category 1 covers eye damage, so H314 also satisfies it.
        ("serious_eye_damage_irritation", "1") => entry(&["H318", "H314"], D, G5),
        ("serious_eye_damage_irritation", "2" | "2A") => entry(&["H319"], W, G7),
        ("serious_eye_damage_irritation", "2B") => entry(&["H320"], W, &[]),
        ("respiratory_sensitization", "1" | "1A" | "1B") => entry(&["H334"], D, G8),
        ("skin_sensitization", "1" | "1A" | "1B") => entry(&["H317"], W, G7),
        ("germ_cell_mutagenicity", "1" | "1A" | "1B") => entry(&["H340"], D, G8),
        ("germ_cell_mutagenicity", "2") => entry(&["H341"], W, G8),
        ("carcinogenicity", "1" | "1A" | "1B") => entry(&["H350"], D, G8),
        ("carcinogenicity", "2") => entry(&["H351"], W, G8),
        ("reproductive_toxicity", "1" | "1A" | "1B") => entry(&["H360"], D, G8),
        ("reproductive_toxicity", "2") => entry(&["H361"], W, G8),
        ("reproductive_toxicity", "lactation") => entry(&["H362"], N, &[]),
        ("stot_single", "1") => entry(&["H370"], D, G8),
        ("stot_single", "2") => entry(&["H371"], W, G8),
        ("stot_single", "3") => choose(entry(&["H335", "H336"], W, G7)),
        ("stot_repeated", "1") => entry(&["H372"], D, G8),
        ("stot_repeated", "2") => entry(&["H373"], W, G8),
        ("aspiration_hazard", "1") => entry(&["H304"], D, G8),
        ("aspiration_hazard", "2") => entry(&["H305"], W, G8),
        ("aquatic_acute", "1") => entry(&["H400"], W, G9),
        ("aquatic_acute", "2") => entry(&["H401"], N, &[]),
        ("aquatic_acute", "3") => entry(&["H402"], N, &[]),
        ("aquatic_chronic", "1") => entry(&["H410"], W, G9),
        ("aquatic_chronic", "2") => entry(&["H411"], N, G9),
        ("aquatic_chronic", "3") => entry(&["H412"], N, &[]),
        ("aquatic_chronic", "4") => entry(&["H413"], N, &[]),
        ("ozone_layer", "1") => entry(&["H420"], W, G7),
        _ => return None,
    })
}

/// Which precedence rules decide the pictograms that are left out.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum LabelRules {
    /// CLP Article 26.
    #[default]
    Clp,
    /// UN GHS 1.4.10.5.3, which has no optional symbols for physical hazards
    /// (the UN Model Regulations govern those).
    Un,
}

/// A declared category: an endpoint key or published endpoint name, and a
/// category such as `2`, `1A`, `type B` or `Category 3`.
#[derive(Debug, Clone, Deserialize)]
pub struct Declared {
    pub endpoint: String,
    pub category: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LabelRequest {
    #[serde(default)]
    pub classifications: Vec<Declared>,
    /// Hazard codes the author adds: the choice where a category has two, a
    /// refinement such as `H360FD`, or a supplemental `EUH066`.
    #[serde(default)]
    pub hazard_statements: Vec<String>,
    /// Precautionary codes the author chose.
    #[serde(default)]
    pub precautionary_statements: Vec<String>,
    /// Languages of [`crate::STATEMENT_LANGUAGES`].
    pub languages: Vec<String>,
    #[serde(default)]
    pub rules: LabelRules,
}

#[derive(Debug, Clone, Serialize)]
#[non_exhaustive]
pub struct LabelStatement {
    pub code: String,
    /// `None` where the sources give no text in this language.
    pub text: Option<&'static str>,
    /// The published text has a blank or a choice left to the author.
    pub unfilled: bool,
}

#[derive(Debug, Clone, Serialize)]
#[non_exhaustive]
pub struct LabelText {
    pub language: String,
    pub signal_word: Option<&'static str>,
    pub hazard_statements: Vec<LabelStatement>,
    pub precautionary_statements: Vec<LabelStatement>,
}

#[derive(Debug, Clone, Serialize)]
#[non_exhaustive]
pub struct OmittedPictogram {
    pub pictogram: &'static str,
    pub reason: &'static str,
}

/// The elements of one label. Pictograms are GHS codes; images, sizes, supplier
/// details and the UFI are not part of this.
#[derive(Debug, Clone, Serialize)]
#[non_exhaustive]
pub struct Label {
    pub signal: Option<&'static str>,
    pub pictograms: Vec<&'static str>,
    /// May be left out (CLP Article 26 (1) (a) and (e)).
    pub optional_pictograms: Vec<OmittedPictogram>,
    /// Must not appear.
    pub omitted_pictograms: Vec<OmittedPictogram>,
    pub texts: Vec<LabelText>,
    /// Declarations that decide nothing until the author settles them.
    pub unresolved: Vec<String>,
    pub notes: Vec<String>,
    /// Anything unresolved, a blank to fill, or a text that a language lacks.
    pub requires_review: bool,
}

fn category_token(text: &str) -> String {
    let text = text.trim();
    let text = ["Category ", "category ", "区分", "Division ", "division "]
        .iter()
        .find_map(|p| text.strip_prefix(p))
        .unwrap_or(text)
        .trim();
    if let Some(letter) = ["Type ", "type ", "タイプ"]
        .iter()
        .find_map(|p| text.strip_prefix(p))
    {
        return format!("type {}", letter.trim().to_ascii_uppercase());
    }
    match text.to_ascii_lowercase().as_str() {
        "lactation" => "lactation".into(),
        "unstable" => "unstable".into(),
        _ => text.to_ascii_uppercase(),
    }
}

const GHS01_OPTIONAL: &str = "optional beside GHS01 (CLP Article 26 (1) (a))";
const GHS04_OPTIONAL: &str = "optional beside GHS02 or GHS06 (CLP Article 26 (1) (e))";

/// Why an exclamation mark for `endpoint` gives way to another pictogram.
fn exclamation_gives_way(
    endpoint: &str,
    shown: &BTreeSet<&str>,
    lungs_resp: bool,
) -> Option<&'static str> {
    let irritation = matches!(
        endpoint,
        "skin_corrosion_irritation" | "serious_eye_damage_irritation"
    );
    if shown.contains("GHS06") {
        Some("GHS06 applies")
    } else if irritation && shown.contains("GHS05") {
        Some("GHS05 applies to skin or eye damage")
    } else if (irritation || endpoint == "skin_sensitization") && lungs_resp {
        Some("GHS08 applies for respiratory sensitisation")
    } else {
        None
    }
}

/// Assemble the label elements of the declared categories.
///
/// An unknown language is an error; a category that cannot be read is listed in
/// [`Label::unresolved`].
pub fn label(request: &LabelRequest) -> Result<Label, Error> {
    if request.languages.is_empty() {
        return Err(Error("at least one language is needed".into()));
    }
    for lang in &request.languages {
        statement("H225", lang)?;
    }
    let clean = |c: &String| -> String { c.chars().filter(|c| !c.is_whitespace()).collect() };
    let given: Vec<String> = request.hazard_statements.iter().map(clean).collect();
    let parts: Vec<&str> = given.iter().flat_map(|c| c.split('+')).collect();
    let mut unresolved = Vec::new();
    let mut notes = Vec::new();
    let mut signal = None;
    let mut hazards: BTreeSet<String> = BTreeSet::new();
    let mut used: BTreeSet<&str> = BTreeSet::new();
    // Pictogram -> the endpoints that ask for it.
    let mut wanted: BTreeMap<&'static str, BTreeSet<String>> = BTreeMap::new();
    for declared in &request.classifications {
        let key = endpoint_key(&declared.endpoint).unwrap_or(declared.endpoint.as_str());
        let category = category_token(&declared.category);
        let Some(e) = label_elements(key, &category) else {
            unresolved.push(format!(
                "{} {}: no label elements are known for this category",
                declared.endpoint, declared.category
            ));
            continue;
        };
        // The author's own code wins over the table's where it refines it.
        let own = if e.choose { e.codes } else { &e.codes[..1] };
        let mut chosen: Vec<&str> = parts
            .iter()
            .copied()
            .filter(|p| own.iter().any(|c| p.starts_with(c)))
            .collect();
        if chosen.is_empty() && !e.choose {
            // H314 stated for eye damage covers H318.
            chosen = parts
                .iter()
                .copied()
                .filter(|p| e.codes.contains(p))
                .collect();
        }
        if !chosen.is_empty() {
            used.extend(chosen.iter().copied());
            hazards.extend(chosen.iter().map(|c| c.to_string()));
        } else if e.choose {
            unresolved.push(format!(
                "{key} {category}: state which of {} applies",
                e.codes.join(" or ")
            ));
        } else {
            hazards.insert(e.codes[0].into());
        }
        hazards.extend(e.also.map(String::from));
        signal = match (signal, e.signal) {
            (Some(Signal::Danger), _) | (_, Some(Signal::Danger)) => Some(Signal::Danger),
            (a, b) => a.or(b),
        };
        for p in e.pictograms {
            wanted.entry(p).or_default().insert(key.into());
        }
    }
    for code in &parts {
        if !used.contains(code) && !hazards.contains(*code) {
            if !code.starts_with("EUH") && !request.classifications.is_empty() {
                notes.push(format!("{code} matches no declared category"));
            }
            hazards.insert(code.to_string());
        }
    }
    for code in hazards.iter().chain(&request.precautionary_statements) {
        if statement_languages(code).is_empty() {
            unresolved.push(format!("{code}: no source gives a text for this code"));
        }
    }

    let shown: BTreeSet<&str> = wanted.keys().copied().collect();
    let lungs_resp = wanted
        .get("GHS08")
        .is_some_and(|by| by.contains("respiratory_sensitization"));
    let clp = request.rules == LabelRules::Clp;
    let mut pictograms = Vec::new();
    let mut optional = Vec::new();
    let mut omitted = Vec::new();
    for (&pictogram, endpoints) in &wanted {
        let note = |reason| OmittedPictogram { pictogram, reason };
        match pictogram {
            "GHS02" | "GHS03" if clp && shown.contains("GHS01") => {
                // Type B self-reactive substances and peroxides need both.
                if pictogram == "GHS02"
                    && request
                        .classifications
                        .iter()
                        .any(|d| category_token(&d.category) == "type B")
                {
                    pictograms.push(pictogram);
                } else {
                    optional.push(note(GHS01_OPTIONAL));
                }
            }
            "GHS04" if clp && (shown.contains("GHS02") || shown.contains("GHS06")) => {
                optional.push(note(GHS04_OPTIONAL));
            }
            "GHS07" => {
                let reasons: Vec<_> = endpoints
                    .iter()
                    .map(|e| exclamation_gives_way(e, &shown, lungs_resp))
                    .collect();
                match reasons.first().copied().flatten() {
                    Some(reason) if reasons.iter().all(Option::is_some) => {
                        omitted.push(note(reason));
                    }
                    _ => pictograms.push(pictogram),
                }
            }
            _ => pictograms.push(pictogram),
        }
    }

    let precautions: BTreeSet<String> =
        request.precautionary_statements.iter().map(clean).collect();
    if precautions.len() > 6 {
        notes.push(format!(
            "{} precautionary statements: CLP Article 28 (3) allows more than six only where the hazards need them",
            precautions.len()
        ));
    }
    if hazards.contains("H314") && hazards.contains("H318") {
        notes.push("H318 may be omitted beside H314 (CLP Annex III)".into());
    }
    if hazards.contains("H410") && hazards.contains("H400") {
        notes.push("H400 may be omitted beside H410 (CLP Annex III)".into());
    }

    let mut texts = Vec::new();
    let mut incomplete = false;
    for lang in &request.languages {
        let lang = lang.to_ascii_lowercase();
        let lines = |codes: &BTreeSet<String>| -> Result<Vec<LabelStatement>, Error> {
            codes
                .iter()
                .map(|code| {
                    let text = statement(code, &lang)?;
                    Ok(LabelStatement {
                        code: code.clone(),
                        text,
                        unfilled: text.is_some_and(has_blank),
                    })
                })
                .collect()
        };
        let word = match signal {
            Some(s) => signal_word(s, &lang)?,
            None => None,
        };
        let text = LabelText {
            signal_word: word,
            hazard_statements: lines(&hazards)?,
            precautionary_statements: lines(&precautions)?,
            language: lang,
        };
        incomplete |= (signal.is_some() && word.is_none())
            || text
                .hazard_statements
                .iter()
                .chain(&text.precautionary_statements)
                .any(|s| s.text.is_none() || s.unfilled);
        texts.push(text);
    }

    Ok(Label {
        signal: signal.map(|s| match s {
            Signal::Danger => "danger",
            Signal::Warning => "warning",
        }),
        pictograms,
        optional_pictograms: optional,
        omitted_pictograms: omitted,
        texts,
        requires_review: incomplete || !unresolved.is_empty(),
        unresolved,
        notes,
    })
}

/// [`label`] on the JSON form of [`LabelRequest`], returning JSON.
pub fn label_json(request_json: &str) -> Result<String, Error> {
    let request = serde_json::from_str(request_json).map_err(|e| Error(e.to_string()))?;
    serde_json::to_string(&label(&request)?).map_err(|e| Error(e.to_string()))
}
