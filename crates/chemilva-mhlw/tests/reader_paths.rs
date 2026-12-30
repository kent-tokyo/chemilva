//! RTF, ODT and PPTX text, and repair of almost-JSON replies.
use std::io::Write as _;

use chemilva_mhlw::converter::extractor::extract_text;
use chemilva_mhlw::converter::llm::extract_sds_from_text;
use chemilva_mhlw::{Language, LlmBackend, SdsError, SdsRoot, SourceCountry};

fn package(path: &std::path::Path, parts: &[(&str, &str)]) {
    let mut zip = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
    for (name, body) in parts {
        zip.start_file(*name, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(body.as_bytes()).unwrap();
    }
    zip.finish().unwrap();
}

#[tokio::test]
async fn odt_keeps_spaces_tabs_and_table_rows_and_drops_comments() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.odt");
    let content = r#"<office:document-content
 xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0"
 xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0"
 xmlns:table="urn:oasis:names:tc:opendocument:xmlns:table:1.0">
<office:body><office:text>
<text:tracked-changes><text:p>deleted</text:p></text:tracked-changes>
<text:p>Ethanol<text:s text:c="3"/>x<text:tab/>y<text:line-break/>z<office:annotation><text:p>note</text:p></office:annotation><text:span>end</text:span></text:p>
<table:table><table:table-row><table:table-cell><text:p>CAS</text:p></table:table-cell>
<table:table-cell><text:p>64-17-5</text:p></table:table-cell></table:table-row></table:table>
</office:text></office:body></office:document-content>"#;
    package(&path, &[("content.xml", content)]);
    let text = extract_text(&path).await.unwrap();
    assert!(text.contains("CAS\t64-17-5"), "{text:?}");
    assert!(text.contains("zend"), "{text:?}");
    assert!(
        !text.contains("deleted") && !text.contains("note"),
        "{text:?}"
    );

    for (name, parts) in [
        ("missing.odt", vec![("other.xml", "")]),
        ("broken.odt", vec![("content.xml", "<a>")]),
    ] {
        let path = dir.path().join(name);
        package(&path, &parts);
        assert!(extract_text(&path).await.is_err(), "{name}");
    }
}

#[tokio::test]
async fn pptx_reads_slides_in_order_with_breaks_and_tables() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.pptx");
    let ns = r#"xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main""#;
    let slide = |body: &str| format!("<sld {ns}>{body}</sld>");
    let first = slide(
        "<a:p><a:pPr/><a:r><a:rPr/><a:t>one</a:t></a:r><a:br/><a:tab/><a:t>two</a:t></a:p>\
<a:tbl><a:tr><a:tc><a:p><a:t>CAS</a:t></a:p></a:tc><a:tc><a:p><a:t>64-17-5</a:t></a:p></a:tc></a:tr></a:tbl>\
<Fallback><a:p><a:t>hidden</a:t></a:p></Fallback><a:p/>",
    );
    let second = slide("<a:p><a:t>last</a:t></a:p>");
    package(
        &path,
        &[
            (
                "ppt/_rels/presentation.xml.rels",
                r#"<Relationships><Relationship Id="r1" Target="slides/s1.xml"/><Relationship Id="r2" Target="/ppt/slides/s2.xml"/></Relationships>"#,
            ),
            (
                "ppt/presentation.xml",
                r#"<presentation xmlns:r="urn:r"><sldId r:id="r1"/><sldId r:id="r2"/><sldId r:id="gone"/></presentation>"#,
            ),
            ("ppt/slides/s1.xml", &first),
            ("ppt/slides/s2.xml", &second),
        ],
    );
    let text = extract_text(&path).await.unwrap();
    assert!(text.contains("CAS\t64-17-5"), "{text:?}");
    assert!(text.find("one").unwrap() < text.find("last").unwrap());
    assert!(!text.contains("hidden"), "{text:?}");
}

#[tokio::test]
async fn rtf_decodes_code_pages_unicode_and_skips_destinations() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.rtf");
    let body = concat!(
        r"{\rtf1\ansi\ansicpg932{\fonttbl{\f0 Arial;}}{\*\unknown skip}",
        r"\'83G\'83^\par ",
        r"\uc1\u21270?\u23398?\par ",
        r"a\tab b\line c\~d\_e\{f\}\\g\emdash h\endash i\bullet j",
        r"\cell k\row\sect\page {\pict 0102}\bin3 xyz z}",
    );
    std::fs::write(&path, body).unwrap();
    let text = extract_text(&path).await.unwrap();
    for expected in ["エタ", "化学", "{f}", "\\g"] {
        assert!(text.contains(expected), "{expected}: {text:?}");
    }
    assert!(
        !text.contains("Arial") && !text.contains("skip"),
        "{text:?}"
    );
    for page in ["936", "949", "950", "874", "1251", "65001", "1"] {
        std::fs::write(&path, format!(r"{{\rtf1\ansicpg{page} ok}}")).unwrap();
        assert!(extract_text(&path).await.unwrap().contains("ok"), "{page}");
    }
}

/// Answers both passes with the same text and keeps the system prompt.
struct Reply(&'static str, std::sync::Mutex<String>);

impl LlmBackend for Reply {
    async fn complete(&self, system: &str, _user: &str) -> Result<String, SdsError> {
        *self.1.lock().unwrap() = system.to_string();
        Ok(self.0.to_string())
    }
}

async fn parsed(reply: &'static str) -> SdsRoot {
    let backend = Reply(reply, Default::default());
    extract_sds_from_text(&backend, "text", None, None)
        .await
        .unwrap()
        .0
}

#[tokio::test]
async fn almost_json_is_repaired() {
    let name = "/Identification/TradeProductIdentity/TradeNameEN";
    for reply in [
        r#"{"Identification": {"TradeProductIdentity": {"TradeNameEN": "X",},},}"#,
        r#"{"Identification": {"TradeProductIdentity": {"TradeNameEN": "X""#,
        r#"{"Identification": {"TradeProductIdentity": {"TradeNameEN": "X"]}}}"#,
        r#"{"Identification": {"TradeProductIdentity": {"TradeNameEN": "a "b" c"}}}"#,
        "```json\n{\"Identification\": {\"TradeProductIdentity\": {\"TradeNameEN\": \"X\"}}}\n```",
    ] {
        let value = serde_json::to_value(parsed(reply).await).unwrap();
        assert!(value.pointer(name).is_some(), "{reply}: {value}");
    }
    let sds = parsed(
        r#"{"Composition": {"CompositionAndConcentration": [{} {}]},
            "PhysicalChemicalProperties": {"BasePhysicalChemicalProperties":
              {"Colour": {"FullText": ["white", "grey"]},
               "Odour": {"AdditionalInfo": {"FullText": "faint"}},
               "PhysicalState": {"FullText": "solid"}}},
            "StabilityReactivity": {"ReactivityDescription": ["a", "b"]}}"#,
    )
    .await;
    let value = serde_json::to_value(sds).unwrap();
    let base = &value["PhysicalChemicalProperties"]["BasePhysicalChemicalProperties"];
    assert_eq!(base["Odour"], "faint", "{value}");
    assert_eq!(base["PhysicalState"], "solid", "{value}");
    assert!(
        base["Colour"].as_str().unwrap().contains("white"),
        "{value}"
    );
}

#[tokio::test]
async fn the_prompt_carries_the_rules_of_the_country_and_language() {
    for (language, country, expected) in [
        (Language::Japanese, SourceCountry::Japan, "JIS Z 7253"),
        (Language::English, SourceCountry::Eu, "GHS/OSHA"),
        (Language::ChineseSimplified, SourceCountry::China, "GBZ 2"),
        (
            Language::ChineseTraditional,
            SourceCountry::Taiwan,
            "CNS 15030",
        ),
        (Language::Korean, SourceCountry::Korea, "K-GHS"),
    ] {
        let backend = Reply("{}", Default::default());
        extract_sds_from_text(&backend, "text", Some(language), Some(country))
            .await
            .unwrap();
        let system = backend.1.lock().unwrap().clone();
        assert!(system.contains(expected), "{language:?}: {expected}");
    }
}
