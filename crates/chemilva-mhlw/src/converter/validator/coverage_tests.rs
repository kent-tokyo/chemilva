//! Country rules and source verification, private to the validator.
use super::country::validate_country;
use super::source::verify_against_source;
use crate::{SdsRoot, SourceCountry};
use serde_json::{json, Value};

fn sds(v: Value) -> SdsRoot {
    serde_json::from_value(v).unwrap()
}

fn has(warnings: &[String], needle: &str) -> bool {
    warnings.iter().any(|w| w.contains(needle))
}

fn faulty() -> SdsRoot {
    sds(json!({"Identification": {"TradeProductIdentity": {"TradeNameEN": "N/A"}}}))
}

#[test]
fn every_country_adds_its_own_checks() {
    let s = faulty();
    for (c, tag) in [
        (SourceCountry::China, "[China]"),
        (SourceCountry::Taiwan, "[Taiwan]"),
        (SourceCountry::Korea, "[Korea]"),
        (SourceCountry::Eu, "[EU]"),
        (SourceCountry::UnitedStates, "[US]"),
    ] {
        assert!(has(&validate_country(&s, c), tag), "{tag}");
    }
    assert!(validate_country(&s, SourceCountry::Japan).is_empty());
    let with_phone = sds(json!({"Identification": {
        "SupplierInformation": {"EmergencyContact": [{"Phone": "1"}]}}}));
    assert!(validate_country(&with_phone, SourceCountry::Korea).is_empty());
    let china = validate_country(&with_phone, SourceCountry::China);
    assert!(
        has(&china, "Section 15") && !has(&china, "Section 1:"),
        "{china:?}"
    );
    let domestic = sds(json!({"Identification": {
        "DomesticManufacturerInformation": {"EmergencyContact": [{"Phone": "1"}]}}}));
    assert!(validate_country(&domestic, SourceCountry::Eu).is_empty());
}

#[test]
fn values_absent_from_the_source_are_reported() {
    let s = sds(json!({
        "Identification": {"TradeProductIdentity": {"TradeNameJP": "架空洗浄剤ABC", "TradeNameEN": "Fictional Cleaner"}},
        "Composition": {"CompositionAndConcentration": [{"SubstanceIdentifiers": {
            "SubstanceNames": {"IupacName": "1,1,2-trichloroethane-with-a-very-long-systematic-name(extra)",
                               "GenericName": "イソプロピルβD(-)チオガラクトピラノシド"},
            "SubstanceIdentity": {"CASno": {"FullText": ["67-64-1"]}}}}]}
    }));
    let w = verify_against_source(&s, "Product: something else entirely", &[]);
    assert!(has(&w, "SourceVerify"), "{w:#?}");
    assert!(has(&w, "language hallucination"), "{w:#?}");
    let source = "架空洗浄剤 ABC Fictional Cleaner 67-64-1 \
                  1,1,2-trichloroethane-with-a-very-long イソプロピルβDチオガラクトピラノシド";
    let w = verify_against_source(&s, source, &[]);
    assert!(!has(&w, "TradeName"), "{w:#?}");
    assert!(verify_against_source(&sds(json!({})), "", &[]).is_empty());
}
