//! The hand-derived JIS Z 7252 cases of `validation/jis-mixtures/cases.json`.
//!
//! Each expected category was worked out from the cited table of the Ministry of
//! Health, Labour and Welfare document, not copied from this engine's output.

use chemilva_classify::{Mixture, RuleBook, Verdict, classify};
use serde_json::Value;

fn cases() -> Value {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../validation/jis-mixtures/cases.json"
    );
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

#[test]
fn engine_matches_the_hand_derived_jis_cases() {
    let file = cases();
    let list = file["cases"].as_array().unwrap();
    assert!(
        list.len() >= 300,
        "the reference set shrank to {}",
        list.len()
    );
    let mut wrong = Vec::new();
    for case in list {
        let mixture: Mixture = serde_json::from_value(case["mixture"].clone()).unwrap();
        let endpoint = case["endpoint"].as_str().unwrap();
        let report = classify(&mixture, RuleBook::Jis).unwrap();
        let outcome = report
            .outcomes
            .iter()
            .find(|o| o.endpoint == endpoint)
            .unwrap_or_else(|| panic!("no outcome for {endpoint}"));
        let got = match &outcome.verdict {
            Verdict::Classified { category } => Some(category.clone()),
            Verdict::NotClassified => None,
            other => Some(format!("{other:?}")),
        };
        let expected = case["expected"].as_str().map(str::to_string);
        if got != expected {
            wrong.push(format!(
                "{}: expected {expected:?}, got {got:?}",
                case["id"].as_str().unwrap()
            ));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
