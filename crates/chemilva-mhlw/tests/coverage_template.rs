//! Template filling and enrichment of inputs that need no network.
use std::io::{Read as _, Write as _};

use chemilva_mhlw::{
    fill_template, generate_with_detailed_enrichment, generate_with_enrichment, ProductInput,
    SdsRoot, UnavailableNormalizer,
};
use serde_json::json;

fn template(path: &std::path::Path) {
    let body = "<w:t>{{TradeNameEN}}|{{Identification.TradeProductIdentity.TradeNameEN}}|\
{{IssueDate}}|{{RevisionDate}}|{{Unknown}}|{{CompanyName}}</w:t>";
    let mut zip = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
    for name in ["word/document.xml", "word/header1.xml", "other.bin"] {
        zip.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(body.as_bytes()).unwrap();
    }
    zip.finish().unwrap();
}

#[test]
fn placeholders_are_filled_in_text_parts_only() {
    let dir = tempfile::tempdir().unwrap();
    let (input, output) = (dir.path().join("t.docx"), dir.path().join("o.docx"));
    template(&input);
    let sds: SdsRoot = serde_json::from_value(json!({
        "Datasheet": {"IssueDate": "2025-01-01", "RevisionDate": ["a", "b"]},
        "Identification": {"TradeProductIdentity": {"TradeNameEN": "A & B"},
            "SupplierInformation": {"CompanyName": "X\nY"}}
    }))
    .unwrap();
    fill_template(&sds, &input, &output).unwrap();
    let mut zip = zip::ZipArchive::new(std::fs::File::open(&output).unwrap()).unwrap();
    let mut text = |name: &str| {
        let mut s = String::new();
        zip.by_name(name).unwrap().read_to_string(&mut s).unwrap();
        s
    };
    let document = text("word/document.xml");
    assert!(
        document.contains("A &amp; B|A &amp; B|2025-01-01|a"),
        "{document}"
    );
    assert!(document.contains("X</w:t><w:br/>"), "{document}");
    assert!(!document.contains("{{Unknown}}"), "{document}");
    assert!(text("other.bin").contains("{{TradeNameEN}}"));
    assert!(fill_template(&sds, &dir.path().join("none.docx"), &output).is_err());
    std::fs::write(&input, b"not a zip").unwrap();
    assert!(fill_template(&sds, &input, &output).is_err());
}

fn input(cas: serde_json::Value) -> ProductInput {
    serde_json::from_value(json!({
        "trade_name": "Test", "supplier": {"company_name": "X"},
        "components": [{"name": "a", "cas_number": cas, "concentration": {"exact": 100, "unit": "mass%"}}]
    }))
    .unwrap()
}

#[tokio::test]
async fn a_malformed_cas_number_is_never_sent_out() {
    let client = chemilva_mhlw::http_client_builder().build().unwrap();
    // The malformed number is refused before any request is made.
    let basic = generate_with_enrichment(&input(json!("bad")), &client).await;
    assert!(!basic.unresolved.is_empty());
    let detailed =
        generate_with_detailed_enrichment(&input(json!("bad")), &client, &UnavailableNormalizer)
            .await;
    assert!(!detailed.unresolved.is_empty());
    let none = generate_with_enrichment(&input(json!(null)), &client).await;
    assert!(!none.unresolved.is_empty());
}
