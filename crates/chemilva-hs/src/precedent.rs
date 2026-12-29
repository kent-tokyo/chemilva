//! Japan Customs' published advance rulings (事前教示回答事例) for chapters 28,
//! 29 and 38. A ruling answers one applicant about one product. It is shown as
//! something to read and never decides a candidate.
use crate::Code;
use crate::text::fold;
use chemilva_core::{Date, Error};
use serde::{Deserialize, Serialize};

const RULINGS: &str = include_str!("../data/jp-rulings.json");
const SHOWN: usize = 5;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Precedent {
    /// Registration number.
    pub id: String,
    /// The statistical code the ruling gave, under the tariff of its time.
    pub code: String,
    /// The general name customs gave the goods.
    pub name: String,
    /// The start of the published description.
    pub summary: String,
    pub date: Date,
    pub url: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Rulings {
    #[allow(dead_code)]
    retrieved_on: Date,
    #[allow(dead_code)]
    publisher: String,
    #[allow(dead_code)]
    terms_url: String,
    #[allow(dead_code)]
    attribution: String,
    rulings: Vec<Precedent>,
}

impl Rulings {
    pub(crate) fn bundled() -> Result<Self, Error> {
        serde_json::from_str(RULINGS).map_err(|e| Error(e.to_string()))
    }

    /// Rulings that mention the product's name, those naming it first, newest
    /// first.
    pub(crate) fn about(&self, name: &str) -> Vec<Precedent> {
        let wanted = fold(name);
        // Very short names match unrelated words.
        let long_enough = wanted.chars().count() >= if wanted.is_ascii() { 4 } else { 3 };
        if !long_enough {
            return Vec::new();
        }
        let mut found: Vec<(bool, &Precedent)> = self
            .rulings
            .iter()
            .filter_map(|r| {
                let named = fold(&r.name).contains(&wanted);
                (named || fold(&r.summary).contains(&wanted)).then_some((named, r))
            })
            .collect();
        found.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.date.cmp(&a.1.date)));
        found
            .into_iter()
            .take(SHOWN)
            .map(|(_, r)| r.clone())
            .collect()
    }
}

impl Precedent {
    /// The six digits of the ruled code.
    pub fn subheading(&self) -> Option<Code> {
        let digits: String = self.code.chars().filter(char::is_ascii_digit).collect();
        digits.get(..6)?.parse().ok()
    }
}
