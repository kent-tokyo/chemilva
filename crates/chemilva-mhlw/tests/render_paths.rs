//! Country gap reports, DOCX tables and file extraction.
use std::io::Read as _;

use chemilva_mhlw::converter::extractor::{
    detect_format_str, extract_text, extract_text_limited, InputFormat,
};
use chemilva_mhlw::converter::{generate_compliance_diff, render_docx, render_pdf};
use chemilva_mhlw::{Language, SdsError, SdsRoot, SourceCountry};

fn sds(value: serde_json::Value) -> SdsRoot {
    serde_json::from_value(value).unwrap()
}

/// Everything the country checks look for.
fn complete(contact_key: &str) -> SdsRoot {
    let contact = serde_json::json!([{"Phone": "110"}]);
    let mut identification = serde_json::json!({
        "SupplierInformation": {"CompanyName": "C", "Address": "A", "Phone": "1",
            "Email": "a@example.invalid"}
    });
    identification[contact_key]["EmergencyContact"] = contact;
    sds(serde_json::json!({
        "Identification": identification,
        "ExposureControlPersonalProtection": {"AdditionalInfo":
            {"FullText": ["GBZ 2 OSHA PEL ACGIH TLV"]}},
        "ToxicologicalInformation": [{"AcuteToxicity": {"ExposureRoute": [{}]}}],
        "RegulatoryInformation": {"AdditionalInfo": {"FullText": [
            "危险化学品 K-REACH 毒性化學物質 REACH CLP"]}}
    }))
}

#[test]
fn a_complete_sheet_has_no_gaps_outside_japan() {
    for contact_key in ["SupplierInformation", "DomesticManufacturerInformation"] {
        for country in [
            SourceCountry::China,
            SourceCountry::Korea,
            SourceCountry::Taiwan,
            SourceCountry::Eu,
            SourceCountry::UnitedStates,
        ] {
            let report = generate_compliance_diff(&complete(contact_key), country);
            assert_eq!(report.gap_count, 0, "{contact_key}: {:?}", report.gaps);
        }
    }
    for country in [
        SourceCountry::China,
        SourceCountry::Korea,
        SourceCountry::Taiwan,
    ] {
        let report = generate_compliance_diff(&SdsRoot::default(), country);
        assert!(report.gaps.iter().any(|g| g.section == 1), "{country:?}");
        assert!(report.gaps.iter().any(|g| g.section == 15), "{country:?}");
    }
}

fn rich_sheet() -> SdsRoot {
    let range = |v: serde_json::Value| serde_json::json!({"NumericRangeWithUnitAndQualifier": v});
    sds(serde_json::json!({
        "Datasheet": {"IssueDate": "2026-12-30"},
        "Identification": {"TradeProductIdentity": {"TradeNameEN": "Rich",
            "ProductNoUser": ["P1", "P2"]},
            "SupplierInformation": {"CompanyName": "Line one\nLine two"}},
        "HazardIdentification": {
            "Classification": {"PhysicochemicalEffect": {"FlammableLiquids": "Category 2"}},
            "HazardLabelling": {"SignalWord": "Danger", "HazardPictogram": ["GHS02", "GHS07"],
                "HazardStatement": [{"HazardStatementCode": "H225"},
                    {"FullText": "free statement"}],
                "PrecautionaryStatements": {
                    "Prevention": [{"PrecautionaryStatementCode": "P210"}], "Response": []},
                "AdditionalInfo": {"FullText": ["labelling note"]}}},
        "Composition": {"CompositionAndConcentration": [
            {"SubstanceIdentifiers": {"CommonName": {"OtherName": ["Common"]},
                "SubstanceIdentity": {"CASno": {"FullText": ["64-17-5"]}}},
             "Concentration": range(serde_json::json!({
                "LowerValue": {"Value": 1.0}, "UpperValue": {"Value": 5.0}, "Unit": "%"})),
             "AdditionalInfo": {"FullText": ["composition note"]}},
            {"Concentration": {"AdditionalInfo": {"FullText": ["trace"]}}}
        ]},
        "PhysicalChemicalProperties": {"BasePhysicalChemicalProperties": {
            "PhysicalState": "liquid",
            "Colour": "colourless",
            "Odour": "sweet",
            "OdourThreshold": range(serde_json::json!({
                "ExactValue": {"Value": 7.0, "ValueSymbol": "<"}}))
        }, "AdditionalInfo": {"FullText": ["property note"]}},
        "ToxicologicalInformation": [
            {"AcuteToxicity": {"AdditionalInfo": {"FullText": ["first"]}}},
            {"AcuteToxicity": {"AdditionalInfo": {"FullText": ["second"]}}}
        ]
    }))
}

fn docx_text(sds: &SdsRoot, lang: Language) -> String {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("out.docx");
    render_docx(sds, &out, lang).unwrap();
    let mut zip = zip::ZipArchive::new(std::fs::File::open(&out).unwrap()).unwrap();
    let mut text = String::new();
    zip.by_name("word/document.xml")
        .unwrap()
        .read_to_string(&mut text)
        .unwrap();
    text
}

#[test]
fn docx_tables_carry_the_values_in_every_language() {
    for lang in [
        Language::Japanese,
        Language::English,
        Language::ChineseSimplified,
        Language::ChineseTraditional,
        Language::Korean,
    ] {
        let text = docx_text(&rich_sheet(), lang);
        for expected in [
            "Rich",
            "Line one",
            "Line two",
            "Category 2",
            "H225",
            "P210",
            "labelling note",
            "Common",
            "64-17-5",
            "1.0–5.0 %",
            "composition note",
            "colourless",
            "sweet",
            "&lt;7",
            "property note",
            "[2]",
            "second",
        ] {
            assert!(text.contains(expected), "{lang:?}: {expected}");
        }
    }
}

#[test]
fn extensions_choose_the_reader() {
    for (name, format) in [
        ("https://example.invalid/x", InputFormat::Url),
        ("a.DOCM", InputFormat::Docx),
        ("a.markdown", InputFormat::Markdown),
        ("a.jpeg", InputFormat::Image),
    ] {
        let found = detect_format_str(name).unwrap();
        assert_eq!(
            std::mem::discriminant(&found),
            std::mem::discriminant(&format),
            "{name}"
        );
    }
    for name in ["a.exe", "noextension"] {
        assert!(matches!(
            detect_format_str(name),
            Err(SdsError::UnsupportedFormat(_))
        ));
    }
}

#[tokio::test]
async fn text_like_files_are_read_and_bad_ones_refused() {
    let dir = tempfile::tempdir().unwrap();
    let file = |name: &str, body: &str| {
        let path = dir.path().join(name);
        std::fs::write(&path, body).unwrap();
        path
    };
    for (name, body) in [
        ("a.md", "# Ethanol"),
        ("a.csv", "Ethanol,64-17-5"),
        ("a.tsv", "Ethanol\t64-17-5"),
        ("a.html", "<p>Ethanol</p>"),
        ("a.rtf", r"{\rtf1 Ethanol}"),
    ] {
        let text = extract_text(&file(name, body)).await.unwrap();
        assert!(text.contains("Ethanol"), "{name}: {text}");
    }
    let long = extract_text_limited(&file("long.txt", &"word ".repeat(100)), 20)
        .await
        .unwrap();
    assert!(long.contains("テキスト省略"), "{long}");

    for (name, body) in [
        ("bad.rtf", "plain"),
        ("bad.docx", "plain"),
        ("bad.odt", "plain"),
        ("bad.pptx", "plain"),
    ] {
        assert!(extract_text(&file(name, body)).await.is_err(), "{name}");
    }
    let big = dir.path().join("big.txt");
    std::fs::File::create(&big)
        .unwrap()
        .set_len(200 * 1024 * 1024)
        .unwrap();
    let error = extract_text(&big).await.unwrap_err().to_string();
    assert!(error.contains("too large"), "{error}");
    assert!(extract_text(&dir.path().join("none.txt")).await.is_err());
}

/// The text layer is read without `pdftotext` or `tesseract` being installed.
/// Skipped where no CJK font is installed, which PDF rendering needs.
#[tokio::test]
async fn a_pdf_with_a_text_layer_is_read() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sheet.pdf");
    let pdf = match render_pdf(&rich_sheet(), Language::English) {
        Ok(pdf) => pdf,
        Err(error) => {
            assert!(error.to_string().contains("CJK font"), "{error}");
            return;
        }
    };
    std::fs::write(&path, pdf).unwrap();
    let text = extract_text(&path).await.unwrap();
    assert!(text.contains("64-17-5"), "{text}");
}

#[tokio::test]
async fn a_pdf_without_text_is_reported_or_returned_short() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("broken.pdf");
    std::fs::write(&path, "%PDF-1.4 not really").unwrap();
    // Without tesseract this is `ImageOnlyPdf`; with it, OCR also fails here.
    match extract_text(&path).await {
        Ok(text) => assert!(text.trim().is_empty(), "{text}"),
        Err(error) => assert!(matches!(error, SdsError::ImageOnlyPdf(_)), "{error}"),
    }
}
