//! Every output of one rich sheet, in every language. Invented values only.
use chemilva_mhlw::converter::{export, ConversionReport};
use chemilva_mhlw::{
    convert_bytes_to_json, convert_from_json, convert_url_to_json, prune_empty_fields,
    ConvertConfig, Language, LlmBackend, SdsError, SdsRoot,
};
use serde_json::{json, Value};

const LANGUAGES: [Language; 5] = [
    Language::Japanese,
    Language::English,
    Language::ChineseSimplified,
    Language::ChineseTraditional,
    Language::Korean,
];

fn range(exact: Option<(&str, f64)>, low: Option<(&str, f64)>, high: Option<(&str, f64)>) -> Value {
    let mut r = json!({"Unit": "%"});
    for (key, side) in [
        ("ExactValue", exact),
        ("LowerValue", low),
        ("UpperValue", high),
    ] {
        if let Some((symbol, value)) = side {
            r[key] = json!({"ValueSymbol": symbol, "Value": value});
        }
    }
    json!({"NumericRangeWithUnitAndQualifier": r})
}

fn sheet() -> SdsRoot {
    let ids = |name: &str| {
        json!({"SubstanceNames": {"IupacName": name}, "SubstanceIdentity":
               {"CASno": {"FullText": ["64-17-5"]}}})
    };
    let comp =
        |name: &str, r: Value| json!({"SubstanceIdentifiers": ids(name), "Concentration": r});
    let v = json!({
        "Datasheet": {"IssueDate": "2025-01-01", "RevisionDate": ["2025-02-01"]},
        "Identification": {"TradeProductIdentity": {"TradeNameEN": "Test\nProduct"},
            "SupplierInformation": {"CompanyName": "X"}},
        "HazardIdentification": {
            "HazardLabelling": {"SignalWord": "Danger", "HazardPictogram": ["GHS02"],
                "HazardStatement": [{"HazardStatementCode": "H225", "FullText": "flammable"}],
                "PrecautionaryStatements": {
                    "Prevention": [{"PrecautionaryStatementCode": "P210", "FullText": "keep"}],
                    "Response": [], "Storage": [{"PrecautionaryStatementCode": "P403"}],
                    "Disposal": [{"PrecautionaryStatementCode": "P501"}]},
                "AdditionalInfo": {"FullText": ["label note"]}},
            "Classification": {"PhysicochemicalEffect": {"FlammableLiquids": "区分2"}}
        },
        "Composition": {"CompositionType": "Mixture", "CompositionAndConcentration": [
            comp("exact", range(Some(("eq", 50.0)), None, None)),
            comp("both", range(None, Some(("ge", 1.0)), Some(("le", 2.0)))),
            comp("low", range(None, Some(("", 3.0)), None)),
            comp("high", range(None, None, Some(("", 4.0)))),
            comp("lowsym", range(None, Some((">", 5.0)), None)),
            comp("highsym", range(None, None, Some(("<", 6.0)))),
            comp("none", range(None, None, None)),
            {"SubstanceIdentifiers": ids("no concentration")}
        ]},
        "PhysicalChemicalProperties": {
            "FlashPoint": [range(Some(("eq", 13.0)), None, None)],
            "BoilingPointRelated": [{"AdditionalInfo": {"FullText": ["high"]}}],
            "MeltingPointRelated": [{"ItemName": "m"}],
            "PhValue": [{"NumericRangeWithUnitAndQualifier": {}}]
        },
        "FirstAidMeasures": {"ExposureRoute": {"FirstAidInhalation": {"FullText": ["fresh air"]}}},
        "StabilityReactivity": {"StabilityDescription": "stable"},
        "ToxicologicalInformation": [{"AcuteToxicity": {"AdditionalInfo": {"FullText": ["t"]}}}],
        "OtherInformation": {"Desclaimer": "none"}
    });
    serde_json::from_value(v).unwrap()
}

#[test]
fn every_language_renders_every_format() {
    let s = sheet();
    let dir = tempfile::tempdir().unwrap();
    for (i, lang) in LANGUAGES.into_iter().enumerate() {
        let report = ConversionReport::from_sds(&s, lang, i % 2 == 0, vec![]);
        assert!(!report.standardization_notes.is_empty(), "{lang:?}");
        let text = export::render_text(&s, lang).unwrap();
        assert!(text.contains("H225"), "{lang:?}");
        assert!(export::render_markdown(&s, lang).unwrap().contains("P210"));
        assert!(!export::render_xlsx(&s, lang).unwrap().is_empty());
        let config = ConvertConfig {
            output_language: lang,
            ..ConvertConfig::default()
        };
        let path = dir.path().join(format!("{i}.docx"));
        convert_from_json(&s, &path, &config).unwrap();
        assert!(std::fs::metadata(&path).unwrap().len() > 1000);
    }
}

#[test]
fn empty_values_are_pruned_from_exchange_json() {
    let pruned = prune_empty_fields(
        json!({"a": "", "b": null, "c": [], "d": {}, "e": [null, "", [], {}, 1],
        "f": {"g": "  "}, "h": 0}),
    );
    assert_eq!(pruned, json!({"e": [1], "h": 0}));
}

struct Reply(&'static str);

impl LlmBackend for Reply {
    async fn complete(&self, _system: &str, _user: &str) -> Result<String, SdsError> {
        Ok(self.0.to_string())
    }
}

#[tokio::test]
async fn bytes_and_urls_go_through_the_same_pipeline() {
    let config = ConvertConfig::default();
    let reply = Reply(
        r#"{"Identification": {"TradeProductIdentity": {"TradeNameEN": "Test"}},
        "Composition": {"CompositionAndConcentration": [{"SubstanceIdentifiers": {
            "SubstanceIdentity": {"CASno": {"FullText": ["64-17-5\n67-56-1, 67-64-1"]}}}}]}}"#,
    );
    let (sds, _) = convert_bytes_to_json(b"Safety data sheet\nTest\n", "a.txt", &reply, &config)
        .await
        .unwrap();
    let cas = sds
        .composition
        .unwrap()
        .composition_and_concentration
        .unwrap()[0]
        .substance_identifiers
        .as_ref()
        .and_then(|i| i.substance_identity.as_ref())
        .and_then(|i| i.ca_sno.as_ref())
        .and_then(|c| c.full_text.clone())
        .unwrap();
    assert_eq!(cas, ["64-17-5", "67-56-1", "67-64-1"]);
    let e = convert_url_to_json("http://127.0.0.1/", &reply, &config).await;
    assert!(e.unwrap_err().to_string().contains("private"));
    assert!(convert_bytes_to_json(b"", "a.txt", &reply, &config)
        .await
        .is_err());
    assert!(convert_bytes_to_json(b"x", "a.zzz", &reply, &config)
        .await
        .is_err());
}

/// Repeated entries, flags and notes with no text of their own render in every
/// format without losing the values.
#[test]
fn repeated_entries_and_flags_are_written() {
    let v = json!({
        "Identification": {"TradeProductIdentity": {"TradeNameEN": "Two of each"}},
        "Composition": {"CompositionAndConcentration": [
            {"SubstanceIdentifiers": {"CBI": true,
                "SubstanceNames": {"GenericName": "secret"}}}]},
        "PhysicalChemicalProperties": {"FlashPoint": [
            {"ItemName": "closed cup", "AdditionalInfo": {"FullText": ["13 C", "note"]}},
            {"ItemName": "open cup", "AdditionalInfo": {"FullText": ["16 C"]}}]},
        "ToxicologicalInformation": [
            {"CompositionType": "first-entry", "AcuteToxicity": {"AdditionalInfo": {}}},
            {"CompositionType": "second-entry"}],
        "EcologicalInformation": [
            {"AdditionalInfo": {"FullText": ["eco one"]}},
            {"AdditionalInfo": {"FullText": ["eco two"]}}]
    });
    let s: SdsRoot = serde_json::from_value(v).unwrap();
    let dir = tempfile::tempdir().unwrap();
    for lang in LANGUAGES {
        let text = export::render_text(&s, lang).unwrap();
        for needle in ["first-entry", "second-entry", "eco two", "secret"] {
            assert!(text.contains(needle), "{lang:?} {needle}: {text}");
        }
        assert!(export::render_markdown(&s, lang).unwrap().contains("16 C"));
        assert!(!export::render_xlsx(&s, lang).unwrap().is_empty());
        let config = ConvertConfig {
            output_language: lang,
            ..ConvertConfig::default()
        };
        let path = dir.path().join("two.docx");
        convert_from_json(&s, &path, &config).unwrap();
        assert!(std::fs::metadata(&path).unwrap().len() > 1000);
    }
}

#[test]
fn a_sheet_with_no_sections_says_so_in_each_language() {
    let s: SdsRoot = serde_json::from_value(json!({})).unwrap();
    for (lang, attr, words) in [
        (Language::Japanese, "ja", "抽出されていません"),
        (Language::English, "en", "not extracted"),
        (Language::ChineseSimplified, "zh-Hans", "未提取"),
        (Language::ChineseTraditional, "zh-Hant", "未擷取"),
        (Language::Korean, "ko", "추출되지 않음"),
    ] {
        let html = chemilva_mhlw::converter::html::render_html(&s, lang).unwrap();
        assert!(html.contains(words), "{lang:?}: {html}");
        assert!(html.contains(&format!("lang=\"{attr}\"")), "{lang:?}");
    }
}

/// First the extraction, then the answer of the correction pass.
struct Corrects(std::sync::atomic::AtomicUsize);

impl LlmBackend for Corrects {
    async fn complete(&self, system: &str, _user: &str) -> Result<String, SdsError> {
        self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        if system.contains("code validator") {
            return Ok(r#"[{"original":"H999","corrected":"H225"}]"#.into());
        }
        Ok(r#"{"HazardIdentification": {"HazardLabelling": {
            "HazardStatement": [{"HazardStatementCode": "H999"}]}}}"#
            .into())
    }
}

#[tokio::test]
async fn invalid_codes_are_sent_back_when_correction_is_on() {
    let config = ConvertConfig {
        correction: Some(Default::default()),
        ..ConvertConfig::default()
    };
    let backend = Corrects(Default::default());
    let (sds, warnings) = convert_bytes_to_json(
        b"Safety data sheet\nSection 2 H225\n",
        "a.txt",
        &backend,
        &config,
    )
    .await
    .unwrap();
    assert!(serde_json::to_string(&sds).unwrap().contains("H225"));
    assert!(
        warnings.iter().any(|w| w.contains("corrected")),
        "{warnings:?}"
    );
}
