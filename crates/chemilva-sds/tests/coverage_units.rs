//! Every unit of a property value, the checks of unclassified values and of
//! composition totals, and the comparison of renamed components.
use chemilva_sds::{Document, QuantityComparison, StructuredDocument, compare_quantities};
use serde_json::{Value, json};

const BASE: &str = include_str!("fixtures/synthetic-sds.json");

#[test]
fn each_unit_converts_to_its_base() {
    for (a, au, b, bu) in [
        ("1", "mg/l", "1", "g/m3"),
        ("1000", "mg/m3", "1", "g/m3"),
        ("1000000", "µg/m³", "1", "g/m3"),
        ("1", "mg/cm3", "1", "kg/m3"),
        ("1", "bar", "100", "kPa"),
        ("1", "mmHg", "133.322387415", "Pa"),
        ("760", "Torr", "1", "atm"),
        ("1", "psi", "6.894757293168", "kPa"),
        ("1", "St", "100", "cSt"),
        ("1", "m2/s", "1000000", "mm2/s"),
        ("1", "Pa·s", "1000", "mPa·s"),
        ("18.015", "g/mol", "18.015", "kg/kmol"),
        ("1000", "ppb", "1", "ppm"),
        ("1.5", "", "1.5", "dimensionless"),
        ("1.5", "-", "1.5", "無次元"),
        ("10", "wt%", "10", "質量%"),
        ("10", "vol%", "10", "体積%"),
        ("\u{2212}5", "°C", "-5", "℃"),
    ] {
        assert_eq!(
            compare_quantities(a, au, b, bu),
            QuantityComparison::Equal,
            "{a} {au} / {b} {bu}"
        );
    }
}

fn structured(details: Value, edit: impl FnOnce(&mut Value)) -> Vec<String> {
    let mut v: Value = serde_json::from_str(BASE).unwrap();
    v["schema_version"] = json!(2);
    v["details"] = details;
    edit(&mut v);
    let document = StructuredDocument::from_json(&v.to_string()).unwrap();
    document
        .validate()
        .issues
        .into_iter()
        .map(|i| i.code)
        .collect()
}

#[test]
fn an_unclassified_value_needs_a_name_section_unit_and_source() {
    let unclassified = |value: Value| structured(json!({"unclassified_values": [value]}), |_| {});
    let codes = unclassified(json!({"name": " ", "value": "", "section": 3}));
    for code in [
        "property_value",
        "property_section",
        "property_unit_missing",
        "missing_source",
        "property_kind_unstated",
    ] {
        assert!(codes.iter().any(|c| c == code), "{code}: {codes:?}");
    }
    let codes = unclassified(
        json!({"name": "引火点", "value": "10", "unit": "°C", "section": 9,
        "references": [{"source_id": "nowhere", "locator": ""}]}),
    );
    assert!(codes.iter().any(|c| c == "broken_reference"), "{codes:?}");
    assert!(!codes.iter().any(|c| c == "property_value"), "{codes:?}");
}

#[test]
fn a_renamed_component_and_a_changed_basis_ask_for_review() {
    let base: Value = serde_json::from_str(BASE).unwrap();
    let mut changed = base.clone();
    let component = &mut changed["composition"]["components"][0];
    component["name"] = json!("something else");
    component["concentration"]["basis"] = json!("mole_percent");
    let read = |v: &Value| Document::from_json(&v.to_string()).unwrap();
    let report = chemilva_sds::compare(&read(&base), &read(&changed));
    let text = serde_json::to_string(&report).unwrap();
    for code in [
        "component_name_changed",
        "concentration_basis_changed",
        "mol%",
    ] {
        assert!(text.contains(code), "{code}: {text}");
    }
}
