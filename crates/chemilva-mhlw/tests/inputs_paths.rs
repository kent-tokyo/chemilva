//! Lenient schema reading, HTML text, Word templates and URL refusal.
use std::io::{Read as _, Write as _};

use chemilva_mhlw::converter::extractor::extract_text_from_html_str;
use chemilva_mhlw::{
    convert_bytes_to_json_with_report, convert_from_template, convert_to_json, convert_url_to_json,
    ConvertConfig, LlmBackend, SdsError, SdsRoot,
};

struct Fixed(&'static str);

impl LlmBackend for Fixed {
    async fn complete(&self, _system: &str, _user: &str) -> Result<String, SdsError> {
        Ok(self.0.to_string())
    }
}

fn read(value: serde_json::Value) -> serde_json::Value {
    serde_json::to_value(serde_json::from_value::<SdsRoot>(value).unwrap()).unwrap()
}

#[test]
fn free_text_fields_accept_strings_arrays_and_nulls() {
    for (given, expected) in [
        (serde_json::json!("a"), Some("a")),
        (serde_json::json!(["a", "", "b"]), Some("a\nb")),
        (serde_json::json!(""), None),
        (serde_json::json!([]), None),
        (serde_json::Value::Null, None),
    ] {
        let out = read(serde_json::json!({"StabilityReactivity":
            {"HazardousDecompositionProducts": {"Substance": given}}}));
        let text = out
            .pointer("/StabilityReactivity/HazardousDecompositionProducts/Substance")
            .and_then(|v| v.as_str());
        assert_eq!(text, expected, "{given}");
    }
    let error = serde_json::from_value::<SdsRoot>(serde_json::json!({"StabilityReactivity":
        {"HazardousDecompositionProducts": {"Substance": 5}}}))
    .unwrap_err();
    assert!(error.to_string().contains("string"), "{error}");
}

#[test]
fn storage_conditions_may_be_a_bare_string() {
    let pointer = "/HandlingAndStorage/Storage/ConditionsForSafeStorage";
    let storage = |v: serde_json::Value| {
        read(
            serde_json::json!({"HandlingAndStorage": {"Storage": {"ConditionsForSafeStorage": v}}}),
        )
        .pointer(pointer)
        .cloned()
    };
    let kept = storage("keep cool".into()).unwrap();
    assert_eq!(kept["TechnicalMeasuresAndStorageConditions"], "keep cool");
    assert_eq!(storage("".into()), None);
    assert_eq!(storage(serde_json::Value::Null), None);
    assert!(storage(serde_json::json!({})).is_some());
}

#[test]
fn a_single_target_organ_entry_is_read_as_a_list() {
    for key in ["SpecificTargetOrganSE", "SpecificTargetOrganRE"] {
        for value in [serde_json::json!({}), serde_json::json!([{}, {}])] {
            let count = value.as_array().map_or(1, Vec::len);
            let out = read(serde_json::json!({"HazardIdentification":
                {"Classification": {"HealthEffect": {key: value}}}}));
            let list = out
                .pointer(&format!(
                    "/HazardIdentification/Classification/HealthEffect/{key}"
                ))
                .and_then(|v| v.as_array())
                .unwrap();
            assert_eq!(list.len(), count, "{key}");
        }
    }
}

#[test]
fn html_keeps_visible_text_and_table_rows() {
    let html = "<html><body><nav>menu</nav><script>x()</script><h1>Title</h1>\
<div><p>One <b>two</b></p></div>\
<table><tr><th>CAS</th><th>64-17-5</th></tr><tr><td> </td></tr></table></body></html>";
    let text = extract_text_from_html_str(html);
    assert!(text.contains("Title"), "{text:?}");
    assert!(text.contains("CAS\t64-17-5\n"), "{text:?}");
    assert!(!text.contains("menu") && !text.contains("x()"), "{text:?}");
    assert_eq!(extract_text_from_html_str("<frameset></frameset>"), "");
}

fn docx(parts: &[(&str, &str)]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(&mut out));
    for (name, body) in parts {
        zip.start_file(*name, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(body.as_bytes()).unwrap();
    }
    zip.finish().unwrap();
    out
}

#[test]
fn a_template_is_filled_in_the_body_header_and_footer() {
    let dir = tempfile::tempdir().unwrap();
    let template = dir.path().join("t.docx");
    let part = "<w:p><w:t>{{TradeNameEN}} {{Missing}} {{CASno.FullText}}{{ open</w:t></w:p>";
    std::fs::write(
        &template,
        docx(&[
            ("word/document.xml", part),
            ("word/header1.xml", part),
            ("word/footer1.xml", part),
            ("word/styles.xml", part),
        ]),
    )
    .unwrap();
    let sds: SdsRoot = serde_json::from_value(serde_json::json!({
        "Identification": {"TradeProductIdentity": {"TradeNameEN": "A & B"}}
    }))
    .unwrap();
    let out = dir.path().join("out.docx");

    convert_from_template(&sds, &template, &out).unwrap();

    let mut zip = zip::ZipArchive::new(std::fs::File::open(&out).unwrap()).unwrap();
    let mut entry = |name: &str| {
        let mut text = String::new();
        zip.by_name(name)
            .unwrap()
            .read_to_string(&mut text)
            .unwrap();
        text
    };
    for name in ["word/document.xml", "word/header1.xml", "word/footer1.xml"] {
        let text = entry(name);
        assert!(text.contains("A &amp; B  {{ open"), "{name}: {text}");
    }
    assert_eq!(entry("word/styles.xml"), part);
}

#[test]
fn template_problems_are_reported() {
    let dir = tempfile::tempdir().unwrap();
    let sds = SdsRoot::default();
    let out = dir.path().join("out.docx");
    let fill = |template: &std::path::Path, out: &std::path::Path| {
        convert_from_template(&sds, template, out)
            .unwrap_err()
            .to_string()
    };
    assert!(fill(&dir.path().join("none.docx"), &out).contains("stat failed"));
    let big = dir.path().join("big.docx");
    std::fs::File::create(&big)
        .unwrap()
        .set_len(51 * 1024 * 1024)
        .unwrap();
    assert!(fill(&big, &out).contains("too large"));
    assert!(fill(dir.path(), &out).contains("open failed"));
    let good = dir.path().join("good.docx");
    std::fs::write(&good, docx(&[("word/document.xml", "x")])).unwrap();
    assert!(fill(&good, &dir.path().join("no/out.docx")).contains("write failed"));
}

#[tokio::test]
async fn private_and_malformed_urls_are_refused() {
    for url in [
        "not a url",
        "data:text/plain,x",
        "http://localhost/sds",
        "http://10.0.0.1/sds",
        "http://[fe80::1]/sds",
        "http://metadata.google.internal/",
    ] {
        let result = convert_url_to_json(url, &Fixed("{}"), &ConvertConfig::default()).await;
        assert!(result.is_err(), "{url}");
    }
}

#[tokio::test]
async fn an_empty_document_and_an_unsupported_language_are_noted() {
    let dir = tempfile::tempdir().unwrap();
    let empty = dir.path().join("empty.txt");
    std::fs::write(&empty, "  \n").unwrap();
    let error = convert_to_json(&empty, &Fixed("{}"), &ConvertConfig::default())
        .await
        .unwrap_err();
    assert!(error.to_string().contains("No text extracted"), "{error}");

    let german = (1..=5)
        .map(|n| {
            chemilva_ghs::sds_heading(&n.to_string(), "de")
                .unwrap()
                .unwrap()
        })
        .collect::<Vec<_>>()
        .join("\n");
    let reply = r#"{"Composition": {"CompositionAndConcentration": [
        {}, {"SubstanceIdentifiers": {}},
        {"SubstanceIdentifiers": {"SubstanceIdentity": {}}},
        {"SubstanceIdentifiers": {"SubstanceIdentity": {"CASno": {}}}}
    ]}}"#;
    let (sds, report) = convert_bytes_to_json_with_report(
        german.as_bytes(),
        "sds.TXT",
        &Fixed(reply),
        &ConvertConfig::default(),
    )
    .await
    .unwrap();
    assert_eq!(report.source_language, "de");
    assert!(report.compliance_diff.is_some());
    let labelling = sds.hazard_identification.unwrap().hazard_labelling.unwrap();
    assert_eq!(labelling.signal_word.as_deref(), Some("N/A"));
}
