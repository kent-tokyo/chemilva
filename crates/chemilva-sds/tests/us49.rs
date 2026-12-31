#![cfg(feature = "transport")]
use chemilva_sds::{StructuredDocument, TransportStatus, check_us49};

fn document(transport: &str) -> StructuredDocument {
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/chemilva/inputs/synthetic-sds.json"
    ))
    .unwrap();
    let mut doc: serde_json::Value = serde_json::from_str(&text).unwrap();
    doc["schema_version"] = 2.into();
    doc["details"] = serde_json::json!({
        "transport": serde_json::from_str::<serde_json::Value>(transport).unwrap()
    });
    StructuredDocument::from_json(&doc.to_string()).unwrap()
}

fn codes(transport: &str) -> (TransportStatus, Vec<String>) {
    let out = check_us49(&document(transport));
    (
        out.status,
        out.findings.into_iter().map(|f| f.code).collect(),
    )
}

#[test]
fn a_matching_entry_is_consistent() {
    let (status, found) = codes(
        r#"{"regulated":true,"un_number":"1090","proper_shipping_name":"ACETONE","hazard_class":"3","packing_group":"II"}"#,
    );
    assert_eq!((status, found.len()), (TransportStatus::Consistent, 0));
    let (status, _) = codes(
        r#"{"un_number":"1170","proper_shipping_name":"Ethyl alcohol","hazard_class":"3","packing_group":"II"}"#,
    );
    assert_eq!(status, TransportStatus::Consistent);
    let (status, _) = codes(
        r#"{"un_number":"1993","proper_shipping_name":"Flammable liquids, n.o.s. (toluene)","hazard_class":"3","packing_group":"III"}"#,
    );
    assert_eq!(status, TransportStatus::Consistent);
}

#[test]
fn differences_ask_for_review() {
    let (status, found) = codes(
        r#"{"regulated":false,"un_number":"1090","proper_shipping_name":"Ketone","hazard_class":"8","subsidiary_classes":["6.1"],"packing_group":"I"}"#,
    );
    assert_eq!(status, TransportStatus::NeedsReview);
    for code in [
        "listed_but_not_regulated",
        "shipping_name_differs",
        "packing_group_differs",
        "hazard_class_differs",
        "subsidiary_class_differs",
    ] {
        assert!(found.iter().any(|f| f == code), "{code}: {found:?}");
    }
    let (status, found) = codes(r#"{"un_number":"9999"}"#);
    assert_eq!(status, TransportStatus::NeedsReview);
    assert_eq!(found, ["un_number_not_in_table"]);
}

#[test]
fn nothing_to_look_up_is_not_evaluated() {
    assert_eq!(
        codes(r#"{"regulated":false}"#).0,
        TransportStatus::NotEvaluated
    );
}

#[test]
fn a_missing_packing_group_is_asked_for_and_json_is_accepted() {
    let (status, found) = codes(r#"{"un_number":"1090","hazard_class":"3"}"#);
    assert_eq!(status, TransportStatus::NeedsReview);
    assert!(
        found.iter().any(|f| f == "packing_group_missing"),
        "{found:?}"
    );
    let text = document(r#"{"un_number":"1090"}"#).to_json().unwrap();
    let report = chemilva_sds::check_us49_json(&text).unwrap();
    assert!(report.contains("packing_group_missing"), "{report}");
    assert!(chemilva_sds::check_us49_json("[]").is_err());
}
