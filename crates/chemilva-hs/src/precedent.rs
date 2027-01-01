//! Japan Customs' published advance rulings (事前教示回答事例) for chapters 28,
//! 29 and 38. A ruling answers one applicant about one product. It is shown as
//! something to read and never decides a candidate.
use crate::Code;
use crate::text::fold;
use chemilva_core::{Date, Error};
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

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
    /// The name and summary of each ruling as `about` compares them.
    #[serde(skip)]
    folded: OnceLock<Vec<(String, String)>>,
}

impl Rulings {
    /// Read once per process.
    pub(crate) fn bundled() -> Result<&'static Self, Error> {
        static BUNDLED: OnceLock<Result<Rulings, Error>> = OnceLock::new();
        BUNDLED
            .get_or_init(|| serde_json::from_str(RULINGS).map_err(|e| Error(e.to_string())))
            .as_ref()
            .map_err(Clone::clone)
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
        let folded = self.folded.get_or_init(|| {
            self.rulings
                .iter()
                .map(|r| (fold(&r.name), fold(&r.summary)))
                .collect()
        });
        let mut found: Vec<(bool, &Precedent)> = self
            .rulings
            .iter()
            .zip(folded)
            .filter_map(|(r, (name, summary))| {
                let named = name.contains(&wanted);
                (named || summary.contains(&wanted)).then_some((named, r))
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
