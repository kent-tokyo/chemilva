//! Synthetic data only; the codes and values describe no real product.
use chemilva_sds::*;
use serde_json::{Value, json};

const BASE: &str = include_str!("fixtures/synthetic-sds.json");

fn document(summary: Value, properties: &[(&str, &str, &str, &str)]) -> StructuredDocument {
    let mut v: Value = serde_json::from_str(BASE).unwrap();
    v["schema_version"] = json!(2);
    v["ghs"] = json!([]);
    v["details"] = json!({"hazard_summary": summary});
    let template = v["properties"][0].clone();
    v["properties"] = properties
        .iter()
        .map(|(name, value, unit, conditions)| {
            let mut p = template.clone();
            p["name"] = json!(name);
            p["value"] = json!(value);
            p["unit"] = json!(unit);
            p["conditions"] = json!(conditions);
            p
        })
        .collect();
    StructuredDocument::from_json(&v.to_string()).unwrap()
}

fn classes(classes: &[(&str, &str)]) -> Vec<Value> {
    classes
        .iter()
        .map(|(e, c)| json!({"endpoint": e, "category": c}))
        .collect()
}

fn label(
    declared: &[(&str, &str)],
    codes: &[&str],
    signal: Option<&str>,
    pictograms: &[&str],
) -> Vec<String> {
    let summary = json!({"classifications": classes(declared), "hazard_statements": codes,
                         "signal_word": signal, "pictograms": pictograms});
    found(&document(summary, &[]))
}

fn found(d: &StructuredDocument) -> Vec<String> {
    d.validate().issues.into_iter().map(|i| i.code).collect()
}

fn value(declared: &[(&str, &str)], property: (&str, &str, &str, &str)) -> Vec<String> {
    let summary = json!({"classifications": classes(declared)});
    found(&document(summary, &[property]))
}

#[test]
fn statements_signal_word_and_pictograms_follow_the_category() {
    let flammable = [("引火性液体", "区分2")];
    let good = label(&flammable, &["H225"], Some("危険"), &["GHS02"]);
    for code in [
        "statement_missing",
        "statement_category_mismatch",
        "signal_word_mismatch",
        "pictogram_missing",
    ] {
        assert!(!good.contains(&code.to_string()), "{code}");
    }
    let bad = label(&flammable, &["H226"], Some("警告"), &["GHS07"]);
    for code in [
        "statement_missing",
        "statement_category_mismatch",
        "signal_word_mismatch",
        "pictogram_missing",
    ] {
        assert!(bad.contains(&code.to_string()), "{code}");
    }
    // Nothing listed is reported as missing label elements, not one by one.
    let empty = label(&flammable, &[], None, &[]);
    assert!(!empty.contains(&"statement_missing".to_string()));
    assert!(!empty.contains(&"pictogram_missing".to_string()));
}

#[test]
fn a_more_severe_pictogram_and_eye_damage_under_h314_are_accepted() {
    let both = [
        ("急性毒性（経口）", "区分3"),
        ("皮膚感作性", "区分1"),
        ("皮膚腐食性/刺激性", "区分2"),
    ];
    let codes = label(&both, &["H301", "H317", "H315"], Some("Danger"), &["GHS06"]);
    assert_eq!(
        codes.iter().filter(|c| *c == "pictogram_missing").count(),
        0,
        "{codes:?}"
    );
    let corrosive = [
        ("皮膚腐食性/刺激性", "区分1"),
        ("眼に対する重篤な損傷性/眼刺激性", "区分1"),
    ];
    let codes = label(&corrosive, &["H314"], Some("Danger"), &["GHS05"]);
    assert!(
        !codes.contains(&"statement_missing".to_string()),
        "{codes:?}"
    );
    assert!(!codes.contains(&"statement_category_mismatch".to_string()));
}

#[test]
fn values_are_compared_with_the_category() {
    let liquid = |c: &'static str| [("引火性液体", c)];
    let bp = "boiling_point_classification".to_string();
    assert!(value(&liquid("区分1"), ("沸点", "80", "°C", "")).contains(&bp));
    assert!(value(&liquid("区分2"), ("沸点", "30", "°C", "")).contains(&bp));
    assert!(!value(&liquid("区分2"), ("沸点", "80", "°C", "")).contains(&bp));

    let ph = "ph_classification".to_string();
    let skin = |c: &'static str| [("皮膚腐食性/刺激性", c)];
    assert!(value(&skin("区分2"), ("pH", "1.5", "", "")).contains(&ph));
    assert!(!value(&skin("区分1"), ("pH", "12.5", "-", "")).contains(&ph));
    assert!(!value(&skin("区分2"), ("pH", "7", "", "")).contains(&ph));
    assert!(!value(&skin("区分2"), ("pH", "約1", "", "")).contains(&ph));

    let visc = "viscosity_classification".to_string();
    let asp = [("誤えん有害性", "区分1")];
    assert!(value(&asp, ("動粘性率", "30", "mm2/s", "40°C")).contains(&visc));
    assert!(!value(&asp, ("動粘性率", "5", "mm2/s", "40°C")).contains(&visc));
    assert!(!value(&asp, ("動粘性率", "30", "mm2/s", "20°C")).contains(&visc));

    let ld = "ld50_classification".to_string();
    let oral = |c: &'static str| [("急性毒性（経口）", c)];
    assert!(value(&oral("区分4"), ("経口LD50", "100", "mg/kg", "")).contains(&ld));
    assert!(!value(&oral("区分3"), ("経口LD50", "100", "mg/kg", "")).contains(&ld));
    assert!(value(&oral("区分3"), ("経口LD50", ">2000", "mg/kg", "")).contains(&ld));
    assert!(value(&oral("区分に該当しない"), ("経口LD50", "100", "mg/kg", "")).contains(&ld));
    assert!(!value(&oral("区分に該当しない"), ("経口LD50", "3000", "mg/kg", "")).contains(&ld));
    assert!(!value(&oral("区分4"), ("経口LD50", "300-2000", "mg/kg", "")).contains(&ld));
    assert!(!value(&oral("区分4"), ("経口LD50", "100", "g/kg", "")).contains(&ld));

    let water = "aquatic_classification".to_string();
    let acute = |c: &'static str| [("水生環境有害性 短期（急性）", c)];
    assert!(value(&acute("区分3"), ("魚類LC50", "0.5", "mg/L", "")).contains(&water));
    assert!(value(&acute("区分1"), ("魚類LC50", "50", "mg/L", "")).contains(&water));
    assert!(!value(&acute("区分1"), ("魚類LC50", "0.5", "mg/L", "")).contains(&water));
}

#[test]
fn detailed_diagnostics_include_the_cross_section_checks() {
    let summary = json!({"classifications": classes(&[("引火性液体", "区分2")]),
                         "hazard_statements": ["H226"], "signal_word": "Danger"});
    let d = document(summary, &[]);
    let report = d.validate_detailed();
    let codes: Vec<_> = report.findings.iter().map(|f| f.code.as_str()).collect();
    assert!(codes.contains(&"statement_missing"), "{codes:?}");
    let ghs = report.checks.iter().find(|c| c.area == Area::Ghs).unwrap();
    assert_eq!(ghs.outcome, Outcome::NeedsReview);
    let plain = d.document.validate_detailed();
    assert!(plain.findings.iter().all(|f| f.code != "statement_missing"));
}

#[test]
fn an_old_issue_date_asks_for_a_review_of_notified_substances() {
    let mut v: Value = serde_json::from_str(BASE).unwrap();
    v["composition"]["components"][0]["cas"] = json!("108-88-3");
    v["issued_on"] = json!("2019-04-01");
    let d = StructuredDocument::from_json(&v.to_string()).unwrap();
    let due = |as_of: &str| {
        let report = screen(&d, &as_of.parse().unwrap()).unwrap();
        report.findings.iter().any(|f| f.code == "review_due")
    };
    assert!(!due("2024-04-01"));
    assert!(due("2026-12-29"));
}
