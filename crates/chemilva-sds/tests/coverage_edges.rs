//! Less common inputs of the exchange format. Synthetic data only.
use chemilva_sds::*;
use serde_json::{Value, json};

const BASE: &str = include_str!("fixtures/synthetic-sds.json");

fn source() -> chemilva_regulatory::Source {
    let base: Value = serde_json::from_str(BASE).unwrap();
    serde_json::from_value(base["sources"]["qa"].clone()).unwrap()
}

fn read(v: &Value) -> MhlwImport {
    from_mhlw(&v.to_string(), Some(source())).unwrap()
}

fn substance(name_key: &str, name: &str, cas: &str) -> Value {
    json!({"SubstanceNames": {name_key: name},
           "SubstanceIdentity": {"CASno": {"FullText": [cas]}}})
}

fn component(identifiers: Value, range: Value) -> Value {
    json!({"SubstanceIdentifiers": identifiers,
           "Concentration": {"NumericRangeWithUnitAndQualifier": range}})
}

fn single() -> Value {
    let mut ids = substance("IupacName", "ethanol", "64-17-5");
    ids["CBI"] = json!(true);
    let other = json!({"CommonName": {"OtherName": ["別名B"]},
        "SubstanceIdentity": {"CASno": {"FullText": ["64-17-5", "67-56-1"]}}, "CBI": true});
    let value = |v: Value| json!([{"NumericRangeWithUnitAndQualifier": v}]);
    let route = |name: &str, result: Value| json!({"ExposureRouteName": name, "Result": [result]});
    let ate = |symbol: &str, v: f64| {
        json!({"Ate": [{"NumericRangeWithUnitAndQualifier":
            {"ExactValue": {"ValueSymbol": symbol, "Value": v}, "Unit": "mg/kg"},
            "AteTypes": "LD50"}]})
    };
    let eco = |kind: &str, lower: Value, upper: Value| {
        let mut range = json!({"Unit": "mg/L"});
        if !lower.is_null() {
            range["LowerValue"] = lower;
        }
        if !upper.is_null() {
            range["UpperValue"] = upper;
        }
        json!({"ValueType": kind, "NumericRangeWithUnitAndQualifier": range})
    };
    let side = |symbol: &str, v: f64| json!({"ValueSymbol": symbol, "Value": v});
    json!({
        "Datasheet": {"IssueDate": "2025-04-01", "VersionNo": ["1"], "SDS-SchemaVersionNo": "1.0"},
        "Identification": {"TradeProductIdentity": {"TradeNameEN": "Test", "ProductNoUser": ["S-1"]},
            "SupplierInformation": {"CompanyName": "X", "Email": "a@example.com"}},
        "HazardIdentification": {
            "Classification": {"HealthEffect": {"SpecificTargetOrganRE": [{"Category": "区分2"}]}},
            "HazardLabelling": {"HazardPictogram": ["見たことのない絵"],
                "PrecautionaryStatements": {"Response": [{"PrecautionaryStatementCode": "P370"}]}},
            "OtherHazardsInfo": {"FullText": "なし"}
        },
        "Composition": {"CompositionType": "化学物質", "CompositionAndConcentration": [
            component(ids, json!({"ExactValue": {"ValueSymbol": "eq", "Value": 60}, "Unit": "Vol-%"})),
            component(other, json!({"UpperValue": {"ValueSymbol": "lt", "Value": 40}, "Unit": "mol-%"})),
            component(substance("CasInventoryName", "C", "7732-18-5"),
                      json!({"LowerValue": {"ValueSymbol": "gt", "Value": 1}, "Unit": "ppm"})),
            {"SubstanceIdentifiers": substance("GenericName", "D", "not-a-cas")}
        ]},
        "PhysicalChemicalProperties": {
            "MeltingPointRelated": value(json!({"LowerValue": side("gt", 1.0), "Unit": "°C"})),
            "BoilingPointRelated": value(json!({"UpperValue": side("lt", 9.0), "Unit": "°C"})),
            "FlashPoint": value(json!({"LowerValue": side("ge", 1.0), "UpperValue": side("le", 3.0), "Unit": "°C"})),
            "ExplosionLimit": value(json!({"LowerValue": side("gt", 1.0), "UpperValue": side("lt", 3.0), "Unit": "%"})),
            "PhValue": value(json!({"ExactValue": side("ca", 7.0)}))
        },
        "ToxicologicalInformation": [{"AcuteToxicity": {"ExposureRoute": [
            route("経口", ate("eq", 100.0)), route("Dermal", ate("ca", 200.0)),
            route("inhalation", ate("eq", 3.0))]}}],
        "EcologicalInformation": [{"EcotoxicologicalInformation": {"AquaticAcuteToxicity": {"Result": [
            eco("LC50", side("ge", 1.0), Value::Null),
            eco("EC50", Value::Null, side("le", 2.0)),
            eco("ErC50", side("ge", 1.0), side("lt", 2.0)),
            eco("NOEC", side("ge", 1.0), Value::Null)]}}}],
        "TransportInformation": {"InternationalRegulations": [
            {"MarinePollutant": "該当", "RegulationName": [{"UnNo": "UN1170", "PackingGroup": "II"}]},
            {"MarinePollutant": "該当", "RegulationName": [{"UnNo": "UN1170", "PackingGroup": "III"}]}]}
    })
}

#[test]
fn single_substance_values_are_read_with_their_notation() {
    let read = read(&single());
    let d = &read.document.document;
    let components = &d.composition.components;
    assert_eq!(components[0].name, "ethanol");
    assert_eq!(components[0].cas.as_deref(), Some("64-17-5"));
    assert_eq!(components[1].name, "別名B");
    assert_eq!(components[1].cas, None);
    assert!(components[1].identity_note.contains("営業秘密 (CBI)"));
    assert!(components[1].identity_note.contains("67-56-1"));
    assert_eq!(components[3].identity_note, "not-a-cas");
    assert_eq!(
        (
            components[0].concentration.min,
            components[0].concentration.max
        ),
        (60.0, 60.0)
    );

    let details = &read.document.details;
    let values: Vec<(&str, &str)> = details
        .unclassified_values
        .iter()
        .map(|v| (v.name.as_str(), v.value.as_str()))
        .collect();
    for expected in [
        ("融点", ">1.0"),
        ("沸点", "<9.0"),
        ("引火点", "1.0〜3.0"),
        ("爆発限界", ">1.0, <3.0"),
        ("pH", "約7.0"),
        ("経口LD50", "100.0"),
        ("経皮LD50", "約200.0"),
        ("魚類LC50", ">=1.0"),
        ("甲殻類EC50", "<=2.0"),
        ("藻類ErC50", ">=1.0, <2.0"),
    ] {
        assert!(values.contains(&expected), "{expected:?}: {values:?}");
    }
    assert!(!values.iter().any(|(n, _)| n.contains("NOEC")));
    let transport = details.transport.as_ref().unwrap();
    assert_eq!(transport.marine_pollutant, Some(true));
    assert_eq!(transport.packing_group, None);
    let hazard = details.hazard_summary.as_ref().unwrap();
    assert_eq!(hazard.pictograms, ["見たことのない絵"]);
    assert_eq!(hazard.precautionary_statements, ["P370"]);
    assert!(read.assumed.iter().any(|a| a.value.contains("0 to 100")));
}

#[test]
fn exporting_reports_what_the_format_cannot_hold() {
    let read = read(&single());
    let written = to_mhlw(&read.document).unwrap();
    let again = from_mhlw(&written.json, Some(source())).unwrap();
    assert_eq!(
        again.document.document.composition.components.len(),
        read.document.document.composition.components.len()
    );
    assert!(written.json.contains("Vol-%"));
}

#[test]
fn a_bad_document_is_refused() {
    assert!(from_mhlw("[]", None).is_err());
    assert!(from_mhlw("{", None).is_err());
    assert!(from_mhlw(r#"{"Datasheet":{},"Datasheet":{}}"#, None).is_err());
}

#[test]
fn entry_points_take_json() {
    let doc = read(&single()).document.to_json().unwrap();
    assert!(validate_json(&doc).unwrap().contains("status"));
    assert!(compare_json(&doc, &doc).is_ok());
    let screened = screen_json(&doc, "2026-06-01").unwrap();
    assert!(screened.contains("identity") && screened.contains("screening"));
    assert!(screen_json(&doc, "not a date").is_err());
    let docs = format!("[{doc}]");
    assert!(
        assess_changes_json(&docs, "[]", "[]")
            .unwrap()
            .contains("affected")
    );
    assert!(assess_changes_json("{}", "[]", "[]").is_err());
    assert!(validate_json("{").is_err());
}

#[test]
fn what_the_format_cannot_hold_is_listed_rather_than_dropped() {
    let mut v: Value = serde_json::from_str(BASE).unwrap();
    v["schema_version"] = json!(2);
    v["supplier"]["contact"] = json!("03-0000-0000");
    v["properties"][0]["value"] = Value::Null;
    v["details"] = json!({"hazard_summary": {"classifications": [
        {"endpoint": "a new class", "category": "1"}]}});
    let document = StructuredDocument::from_json(&v.to_string()).unwrap();
    let written = to_mhlw(&document).unwrap();
    assert!(
        written.json.contains(r#""Phone":"03-0000-0000""#),
        "{}",
        written.json
    );
    assert!(!written.json.contains("Email"), "{}", written.json);
    assert!(
        written
            .not_written
            .iter()
            .any(|i| i.value.contains("a new class")),
        "{:?}",
        written.not_written
    );
}

#[test]
fn an_import_without_an_issue_date_or_with_a_bad_one_is_refused() {
    for sheet in [json!({}), json!({"IssueDate": "yesterday"})] {
        let text = json!({"Datasheet": sheet}).to_string();
        assert!(from_mhlw(&text, Some(source())).is_err(), "{text}");
    }
}
