use chemilva_classify::{Mixture, Reason, Report, RuleBook, Verdict, classify, classify_explained};
use serde_json::{Value, json};

const EP: &str = "skin_corrosion_irritation";

fn comp(id: &str, min: &str, max: &str, class: &str) -> Value {
    json!({"id": id, "concentration": {"min": min, "max": max}, "basis": "mass_percent",
           "classifications": {EP: class}})
}

fn mixture(complete: bool, components: Vec<Value>) -> Mixture {
    serde_json::from_value(json!({"id": "m", "complete": complete, "components": components}))
        .unwrap()
}

fn outcome(r: &Report) -> &chemilva_classify::Outcome {
    r.outcomes.iter().find(|o| o.endpoint == EP).unwrap()
}

#[test]
fn a_single_range_is_cut_at_the_limit() {
    // Corrosive 3 to 8 %: category 2 below 5 %, 1A from 5 %.
    let m = mixture(
        true,
        vec![
            comp("acid", "3", "8", "Category 1A"),
            comp("water", "92", "97", "Not classified"),
        ],
    );
    let report = classify_explained(&m, RuleBook::Clp).unwrap();
    let o = outcome(&report);
    assert!(matches!(
        o.verdict,
        Verdict::Undetermined {
            reason: Reason::Straddles,
            ..
        }
    ));
    let r = o.resolution.as_ref().unwrap();
    let acid = r.pivotal.iter().find(|p| p.component_id == "acid").unwrap();
    let parts: Vec<_> = acid
        .parts
        .iter()
        .map(|p| (p.min.to_string(), p.max.to_string(), p.category.clone()))
        .collect();
    assert_eq!(parts.len(), 2, "{parts:?}");
    assert_eq!(parts[0].0, "3");
    assert_eq!(parts[0].1, "4.999999999");
    assert_eq!(parts[0].2.as_deref(), Some("2"));
    assert_eq!(parts[1].0, "5");
    assert_eq!(parts[1].1, "8");
    assert_eq!(parts[1].2.as_deref(), Some("1A"));
    assert!(r.advice.contains("acid"));
}

#[test]
fn the_plain_report_has_no_resolution() {
    let m = mixture(
        true,
        vec![
            comp("acid", "3", "8", "Category 1A"),
            comp("water", "92", "97", "Not classified"),
        ],
    );
    let report = classify(&m, RuleBook::Clp).unwrap();
    assert!(report.outcomes.iter().all(|o| o.resolution.is_none()));
}

#[test]
fn a_decided_result_is_left_alone() {
    let m = mixture(
        true,
        vec![
            comp("acid", "6", "8", "Category 1A"),
            comp("water", "92", "94", "Not classified"),
        ],
    );
    let report = classify_explained(&m, RuleBook::Clp).unwrap();
    assert!(outcome(&report).resolution.is_none());
}

#[test]
fn two_ranges_that_both_matter_have_no_single_pivot() {
    // Two corrosives that each stay below 5 % alone but together pass it.
    let m = mixture(
        false,
        vec![
            comp("a", "0", "4", "Category 1A"),
            comp("b", "0", "4", "Category 1A"),
        ],
    );
    let report = classify_explained(&m, RuleBook::Clp).unwrap();
    let o = outcome(&report);
    let r = o.resolution.as_ref().unwrap();
    assert_eq!(r.ranged_components, 2);
    assert!(r.pivotal.is_empty(), "{r:?}");
    assert!(r.advice.contains("several"));
}

#[test]
fn an_ingredient_that_cannot_settle_it_is_not_reported() {
    // The unrelated ingredient has a range too but never changes the result.
    let m = mixture(
        false,
        vec![
            comp("acid", "3", "8", "Category 1A"),
            comp("other", "0", "10", "Not classified"),
        ],
    );
    let report = classify_explained(&m, RuleBook::Clp).unwrap();
    let r = outcome(&report).resolution.clone().unwrap();
    assert!(r.pivotal.iter().all(|p| p.component_id == "acid"));
}

#[test]
fn json_carries_the_resolution() {
    let input = json!({"id": "m", "complete": true, "components": [
        comp("acid", "3", "8", "Category 1A"),
        comp("water", "92", "97", "Not classified")]});
    let out =
        chemilva_classify::classify_explained_json(&input.to_string(), RuleBook::Clp).unwrap();
    let v: Value = serde_json::from_str(&out).unwrap();
    let o = v["outcomes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o["endpoint"] == EP)
        .unwrap();
    assert_eq!(o["resolution"]["pivotal"][0]["component_id"], "acid");
    assert_eq!(o["resolution"]["pivotal"][0]["parts"][1]["min"], "5");
}
