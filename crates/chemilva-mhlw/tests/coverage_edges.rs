//! Loose JSON shapes, structural warnings, source verification and URL guards.
use chemilva_mhlw::schema::serde_flex::*;
use chemilva_mhlw::{
    extract_text_from_url, validate, validate_typed, SdsError, SdsRoot, SourceCountry,
};
use serde_json::{json, Value};

fn sds(v: Value) -> SdsRoot {
    serde_json::from_value(v).unwrap()
}

fn has(warnings: &[String], needle: &str) -> bool {
    warnings.iter().any(|w| w.contains(needle))
}

#[test]
fn text_fields_accept_strings_arrays_and_nulls() {
    assert_eq!(flex_string_opt(json!("a")).unwrap().as_deref(), Some("a"));
    assert_eq!(flex_string_opt(json!("")).unwrap(), None);
    assert_eq!(
        flex_string_opt(json!(["a", "", "b"])).unwrap().as_deref(),
        Some("a\nb")
    );
    assert_eq!(flex_string_opt(json!([""])).unwrap(), None);
    assert_eq!(flex_string_opt(Value::Null).unwrap(), None);
    assert!(flex_string_opt(json!(3)).is_err());

    assert_eq!(
        flex_vec_string_opt(json!("a")).unwrap(),
        Some(vec!["a".into()])
    );
    assert_eq!(flex_vec_string_opt(json!("")).unwrap(), None);
    assert_eq!(flex_vec_string_opt(json!(["", ""])).unwrap(), None);
    assert_eq!(flex_vec_string_opt(Value::Null).unwrap(), None);
    assert!(flex_vec_string_opt(json!(true)).is_err());
}

#[test]
fn list_elements_may_be_objects() {
    let read = |v| flex_vec_string_or_obj_opt(v).unwrap();
    assert_eq!(read(Value::Null), None);
    assert_eq!(read(json!("")), None);
    assert_eq!(read(json!(3)), None);
    assert_eq!(read(json!([""])), None);
    assert_eq!(
        read(json!([
            "a",
            {"ItemName": "n", "AdditionalInfo": {"FullText": ["x", "y"]}},
            {"AdditionalInfo": {"FullText": "z"}},
            {"ItemName": "only name"},
            {"Other": 1},
            7
        ]))
        .unwrap(),
        ["a", "x / y", "z", "only name", r#"{"Other":1}"#]
    );
}

#[test]
fn single_objects_and_strings_become_lists_or_structs() {
    let organ = json!({"Category": "区分3"});
    assert_eq!(flex_stoase_opt(organ.clone()).unwrap().unwrap().len(), 1);
    assert_eq!(flex_stoare_opt(json!([organ])).unwrap().unwrap().len(), 1);
    assert!(flex_stoase_opt(Value::Null).unwrap().is_none());
    assert!(flex_stoare_opt(json!(5)).is_err());

    assert!(flex_storage_conditions_opt(Value::Null).unwrap().is_none());
    assert!(flex_storage_conditions_opt(json!("")).unwrap().is_none());
    let stored = flex_storage_conditions_opt(json!("cool")).unwrap().unwrap();
    assert_eq!(
        stored.technical_measures_and_storage_conditions.as_deref(),
        Some("cool")
    );
    assert!(flex_storage_conditions_opt(json!({})).unwrap().is_some());
}

#[test]
fn errors_are_sanitised_for_clients() {
    let e = SdsError::LlmApi {
        status: 500,
        message: "secret body".into(),
    };
    assert_eq!(e.display_safe(), "LLM request failed (HTTP 500)");
    assert_eq!(
        SdsError::Config("x".into()).display_safe(),
        "Configuration error: x"
    );
}

#[test]
fn countries_name_their_standard() {
    for (c, name, slug) in [
        (SourceCountry::Japan, "Japan", "jp"),
        (SourceCountry::China, "China", "cn"),
        (SourceCountry::Taiwan, "Taiwan", "tw"),
        (SourceCountry::Korea, "Korea", "kr"),
        (SourceCountry::Eu, "EU", "eu"),
        (SourceCountry::UnitedStates, "United States", "us"),
    ] {
        assert_eq!((c.name_en(), c.slug()), (name, slug));
        assert!(!c.regulatory_standard().is_empty());
    }
}

fn faulty() -> SdsRoot {
    sds(json!({
        "Datasheet": {"IssueDate": "soon", "RevisionDate": ["later"]},
        "Identification": {"TradeProductIdentity": {"TradeNameJP": "不明", "TradeNameEN": "N/A"}},
        "HazardIdentification": {
            "Classification": {"PhysicochemicalEffect": {"FlammableLiquids": "区分2"}},
            "HazardLabelling": {"HazardStatement": [{"HazardStatementCode": "H999"}],
                "PrecautionaryStatements": {"Prevention": [{"PrecautionaryStatementCode": "P999"}]}}
        },
        "Composition": {"CompositionAndConcentration": [
            {"SubstanceIdentifiers": {"SubstanceIdentity": {"CASno": {"FullText": ["64-17-5"]}}},
             "Concentration": {"NumericRangeWithUnitAndQualifier":
                 {"ExactValue": {"Value": 150}, "Unit": "%"}}},
            {"SubstanceIdentifiers": {"SubstanceNames": {"IupacName": "ethanol"}}}
        ]},
        "StabilityReactivity": {},
        "ToxicologicalInformation": [],
        "EcologicalInformation": [],
        "TransportInformation": {"InternationalRegulations": [{"RegulationName": [{"UnNo": "UN1"}]}]}
    }))
}

#[test]
fn structural_warnings_name_the_section() {
    let w = validate(&faulty());
    for needle in [
        "does not look like a valid date",
        "looks like a placeholder",
        "outside the valid range",
        "unknown H-code",
        "Section 4 (FirstAidMeasures)",
        "Section 5 (FireFightingMeasures)",
        "Section 6 (AccidentalReleaseMeasures)",
        "Section 7 (HandlingAndStorage)",
        "Section 8 (ExposureControlPersonalProtection)",
        "Section 9 (PhysicalChemicalProperties)",
        "neither StabilityDescription",
        "Section 11 (ToxicologicalInformation): array is present but empty",
        "Section 12 (EcologicalInformation): array is present but empty",
        "Section 13 (DisposalConsiderations)",
        "Section 15 (RegulatoryInformation)",
        "Section 16 (OtherInformation)",
        "S2-GHS-INCOMPLETE",
        "S3-CAS-WITHOUT-NAME",
        "S3-NAME-WITHOUT-CAS",
        "ProperShippingName is missing",
        "PackingGroup is missing",
    ] {
        assert!(has(&w, needle), "{needle}: {w:#?}");
    }
    let empty = validate(&sds(json!({})));
    for n in ["Section 10", "Section 11", "Section 12", "Section 14"] {
        assert!(has(&empty, n), "{n}: {empty:#?}");
    }
    let typed = validate_typed(&faulty());
    assert!(typed.iter().any(|f| f.rule == "STRUCTURAL"));
    assert!(typed.iter().any(|f| f.level == "HIGH"));
    assert!(typed.iter().all(|f| !f.to_string().is_empty()));
}

#[tokio::test]
async fn private_and_malformed_urls_are_refused() {
    for url in [
        "not a url",
        "mailto:a@example.com",
        "http://127.0.0.1/",
        "http://10.0.0.1/",
        "http://169.254.169.254/latest",
        "http://0.0.0.0/",
        "http://[::1]/",
        "http://[fc00::1]/",
        "http://[fe80::1]/",
        "http://[::ffff:127.0.0.1]/",
        "http://localhost/",
        "http://metadata.google.internal/",
    ] {
        let e = extract_text_from_url(url).await.unwrap_err().to_string();
        assert!(
            e.contains("private") || e.contains("Invalid URL") || e.contains("no host"),
            "{url}: {e}"
        );
    }
}

/// A filled-in section 1 to 3, 9, 14 raises none of the warnings about it, and
/// an empty one raises only those that apply.
#[test]
fn filled_and_hollow_sections_are_told_apart() {
    let filled = sds(json!({
        "Datasheet": {"IssueDate": "2026-01-01", "RevisionDate": ["2026-02-01"]},
        "Identification": {
            "TradeProductIdentity": {"TradeNameEN": "Ethanol"},
            "SupplierInformation": {"CompanyName": "X"}},
        "HazardIdentification": {
            "Classification": {"PhysicalHazard": {"FlammableLiquids": "区分2"}},
            "HazardLabelling": {
                "HazardPictogram": ["GHS02"],
                "SignalWord": "危険",
                "HazardStatement": [{"HazardStatementCode": "H225"}],
                "PrecautionaryStatements": {
                    "Prevention": [{"PrecautionaryStatementCode": "P210"}]}}},
        "Composition": {"CompositionAndConcentration": [
            {"SubstanceIdentifiers": {
                "CommonName": {"OtherName": ["エタノール"]},
                "SubstanceIdentity": {"CASno": {"FullText": ["64-17-5"]}}},
             "Concentration": {"NumericRangeWithUnitAndQualifier":
                {"ExactValue": {"Value": 99}, "Unit": "ppm"}}},
            {}]},
        "PhysicalChemicalProperties": {},
        "TransportInformation": {"InternationalRegulations": [{"RegulationName": [
            {"UnNo": "1170", "ProperShippingName": "ETHANOL", "PackingGroup": "II"},
            {"UnNo": " "}]}]},
        "ToxicologicalInformation": [{}],
        "EcologicalInformation": [{}]
    }));
    let w = validate(&filled);
    for absent in [
        "S2-GHS-INCOMPLETE",
        "S3-",
        "S14-",
        "DUPLICATE",
        "placeholder",
        "valid date",
        "unknown H-code",
        "outside the valid range",
    ] {
        assert!(!has(&w, absent), "{absent}: {w:#?}");
    }
    let hollow = validate(&sds(json!({
        "Identification": {},
        "HazardIdentification": {},
        "Composition": {"CompositionAndConcentration": []}
    })));
    for present in [
        "SupplierInformation is missing",
        "no product name",
        "neither Classification nor HazardLabelling",
        "CompositionAndConcentration is empty",
    ] {
        assert!(has(&hollow, present), "{present}: {hollow:#?}");
    }
}

/// Text read straight from JSON borrows it; objects without text are kept as
/// JSON, and ones that hold nothing but blanks are dropped.
#[test]
fn text_fields_read_from_json_text_and_from_objects() {
    let read = |text: &str| {
        let mut d = serde_json::Deserializer::from_str(text);
        flex_string_opt(&mut d).unwrap()
    };
    assert_eq!(read(r#""""#), None);
    assert_eq!(read(r#""a""#).as_deref(), Some("a"));
    let list = |text: &str| {
        let mut d = serde_json::Deserializer::from_str(text);
        flex_vec_string_opt(&mut d).unwrap()
    };
    assert_eq!(list(r#""""#), None);
    assert_eq!(list(r#""a""#), Some(vec!["a".into()]));
    let objects = flex_vec_string_or_obj_opt(json!([
        {"AdditionalInfo": {"FullText": 3}},
        {"AdditionalInfo": {}, "ItemName": ""},
        "",
        true
    ]))
    .unwrap()
    .unwrap();
    assert_eq!(objects.len(), 2, "{objects:?}");
    assert!(objects[0].contains("FullText"), "{objects:?}");
    assert_eq!(flex_vec_string_or_obj_opt(json!([])).unwrap(), None);
}
