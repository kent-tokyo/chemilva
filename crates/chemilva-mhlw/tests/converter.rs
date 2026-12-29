//! Checks on an extracted SDS: validation, source verification, correction and
//! DOCX rendering.

use std::io::Read as _;
use std::sync::Mutex;

use chemilva_mhlw::converter::corrector::{apply_correction_pass, CorrectionConfig};
use chemilva_mhlw::converter::validator::{
    collect_findings, validate, validate_country, validate_typed, verify_against_source,
    ValidationFinding,
};
use chemilva_mhlw::converter::{render_docx, LlmBackend};
use chemilva_mhlw::{Language, SdsError, SdsRoot, SourceCountry};

const PROBLEM_SDS: &str = include_str!("fixtures/problem_sds.json");

fn sds(json: &str) -> SdsRoot {
    serde_json::from_str(json).unwrap()
}

fn assert_contains(warnings: &[String], needle: &str) {
    assert!(
        warnings.iter().any(|w| w.contains(needle)),
        "no warning contains {needle:?}: {warnings:#?}"
    );
}

#[test]
fn validate_names_every_problem() {
    let warnings = validate(&sds(PROBLEM_SDS));
    for needle in [
        "unknown H-code 'H999'",
        "unknown P-code 'P999'",
        "CAS check digit mismatch '64-17-4'",
        "invalid CAS format 'bad'",
        "Section 4 (FirstAidMeasures): section not extracted",
        "neither StabilityDescription nor ReactivityDescription",
        "Section 11 (ToxicologicalInformation): array is present but empty",
        "Section 12 (EcologicalInformation): array is present but empty",
        "Datasheet.IssueDate 'soon'",
        "Datasheet.RevisionDate 'later'",
        "TradeNameEN): value 'N/A' looks like a placeholder",
        "concentration 120% is outside",
        "HazardPictogram is empty",
        "SignalWord is missing",
        "[HIGH][S3-NAME-WITHOUT-CAS] Section 3 (Composition[1])",
        "[HIGH][S3-CAS-WITHOUT-NAME] Section 3 (Composition[2])",
        "H-code 'H225' appears more than once",
        "P-code 'P210' appears more than once",
        "PackingGroup is missing",
        "ProperShippingName is missing",
        "[MED][S9-VALUE-WITHOUT-UNIT]",
    ] {
        assert_contains(&warnings, needle);
    }
}

#[test]
fn validate_of_an_empty_sds_reports_sixteen_missing_sections() {
    let warnings = validate(&sds("{}"));
    let missing = warnings
        .iter()
        .filter(|w| w.contains("section not extracted"))
        .count();
    assert_eq!(missing, 16, "{warnings:#?}");
    let found = validate_typed(&sds("{}"));
    assert!(found
        .iter()
        .all(|f| f.level == "WARN" && f.rule == "STRUCTURAL"));
}

#[test]
fn labelling_without_statements_or_classification_is_reported() {
    let classified = sds(r#"{"HazardIdentification": {"Classification": {
        "PhysicochemicalEffect": {"FlammableLiquids": "Category 2"}}}}"#);
    assert_contains(&validate(&classified), "HazardStatement is absent");

    let neither = sds(r#"{"HazardIdentification": {},
        "Identification": {"TradeProductIdentity": {}},
        "Composition": {"CompositionAndConcentration": []}}"#);
    let warnings = validate(&neither);
    assert_contains(&warnings, "neither Classification nor HazardLabelling");
    assert_contains(&warnings, "no product name");
    assert_contains(&warnings, "SupplierInformation is missing");
    assert_contains(&warnings, "CompositionAndConcentration is empty");
}

#[test]
fn country_checks_ask_for_an_emergency_phone() {
    let without = sds("{}");
    let with = sds(r#"{"Identification": {"SupplierInformation":
        {"EmergencyContact": [{"Phone": "119"}]}},
        "RegulatoryInformation": {"AdditionalInfo": {"FullText": ["GB 13690"]}}}"#);
    for (country, tag) in [
        (SourceCountry::China, "[China]"),
        (SourceCountry::Korea, "[Korea]"),
        (SourceCountry::Taiwan, "[Taiwan]"),
        (SourceCountry::Eu, "[EU]"),
        (SourceCountry::UnitedStates, "[US]"),
    ] {
        assert_contains(&validate_country(&without, country), tag);
        assert!(validate_country(&with, country).is_empty(), "{tag}");
    }
    assert!(validate_country(&without, SourceCountry::Japan).is_empty());
    assert_eq!(validate_country(&without, SourceCountry::China).len(), 2);
}

#[test]
fn source_verification_flags_values_missing_from_the_document() {
    let extracted = sds(r#"{"Identification": {
            "TradeProductIdentity": {"TradeNameJP": "テストようざい", "TradeNameEN": "Invented Solvent"},
            "SupplierInformation": {"CompanyName": "かがく商事"}},
          "Composition": {"CompositionAndConcentration": [{"SubstanceIdentifiers": {
            "SubstanceNames": {"IupacName": "エタノール", "GenericName": "Imaginol"},
            "SubstanceIdentity": {"CASno": {"FullText": ["64-17-5"]}}}}]}}"#);
    let warnings = verify_against_source(&extracted, "Product: something else", &[]);
    for needle in [
        "likely a language hallucination",
        "'Invented Solvent' not found verbatim",
        "'64-17-5' not found in source text",
        "'Imaginol' not found verbatim",
        "TradeNameJP): 'テストようざい' contains Japanese kana",
        "IupacName): 'エタノール' contains Japanese kana",
        "CompanyName): 'かがく商事' contains Japanese kana",
    ] {
        assert_contains(&warnings, needle);
    }

    // Spacing and full-width differences do not count as missing.
    let source = "テストようざい Invented\n  Solvent かがく商事 エタノール Imaginol CAS 64－17－5";
    let found = verify_against_source(&extracted, source, &[]);
    assert!(found.is_empty(), "{found:#?}");
    // A corrected CAS number is not looked up.
    let skipped = verify_against_source(&extracted, "", &["64-17-5".to_string()]);
    assert!(!skipped.iter().any(|w| w.contains("CAS):")));
}

#[test]
fn findings_cover_bad_codes_and_check_digits() {
    let findings = collect_findings(&sds(PROBLEM_SDS));
    assert_eq!(findings.len(), 3, "{findings:?}");
    assert!(matches!(&findings[0],
        ValidationFinding::UnknownHCode { code, statement_index: 0, .. } if code == "H999"));
    assert!(matches!(&findings[1],
        ValidationFinding::UnknownPCode { code, category, .. }
            if code == "P999" && category.to_string() == "Response"));
    assert!(matches!(
        &findings[2],
        ValidationFinding::CasCheckDigit {
            expected_digit: 5,
            ..
        }
    ));
}

/// Answers with a fixed reply and keeps the prompts it was given.
struct Scripted {
    reply: Result<&'static str, &'static str>,
    prompts: Mutex<Vec<String>>,
}

impl Scripted {
    fn new(reply: Result<&'static str, &'static str>) -> Self {
        Self {
            reply,
            prompts: Mutex::new(Vec::new()),
        }
    }
}

impl LlmBackend for Scripted {
    async fn complete(&self, _system: &str, user: &str) -> Result<String, SdsError> {
        self.prompts.lock().unwrap().push(user.to_string());
        match self.reply {
            Ok(reply) => Ok(reply.to_string()),
            Err(message) => Err(SdsError::LlmParse(message.to_string())),
        }
    }
}

async fn correct(backend: &Scripted) -> (serde_json::Value, Vec<String>) {
    let extracted = sds(PROBLEM_SDS);
    let findings = collect_findings(&extracted);
    let _ = CorrectionConfig::default();
    let result = apply_correction_pass(
        extracted,
        "Section 2 Hazard Identification: highly flammable",
        &findings,
        backend,
        &CorrectionConfig::default(),
    )
    .await;
    (serde_json::to_value(&result.sds).unwrap(), result.notes)
}

#[tokio::test]
async fn correction_replaces_bad_codes_and_the_check_digit() {
    let backend = Scripted::new(Ok(r#"```json
[{"original": "H999", "corrected": "H336", "reason": "context"},
 {"original": "P999", "corrected": "P301+P310", "reason": "context"}]
```"#));

    let (value, notes) = correct(&backend).await;

    let labelling = &value["HazardIdentification"]["HazardLabelling"];
    assert_eq!(
        labelling["HazardStatement"][0]["HazardStatementCode"],
        "H336"
    );
    assert_eq!(
        labelling["PrecautionaryStatements"]["Response"][0]["PrecautionaryStatementCode"],
        "P301+P310"
    );
    let cas = &value["Composition"]["CompositionAndConcentration"][0]["SubstanceIdentifiers"]
        ["SubstanceIdentity"]["CASno"]["FullText"][0];
    assert_eq!(cas, "64-17-5");
    assert!(notes.len() >= 3, "{notes:#?}");
    assert!(backend.prompts.lock().unwrap()[0].contains("P-code (Response)"));
}

#[tokio::test]
async fn correction_keeps_codes_it_cannot_resolve() {
    for reply in [
        Ok(
            r#"[{"original": "H999", "corrected": null, "reason": "unknown"},
              {"original": "P999", "corrected": "P000", "reason": "bad"}]"#,
        ),
        Ok("no array here"),
        Ok("] ["),
        Ok("[not json]"),
        Err("offline"),
    ] {
        let (value, notes) = correct(&Scripted::new(reply)).await;
        let statements = &value["HazardIdentification"]["HazardLabelling"];
        assert_eq!(
            statements["PrecautionaryStatements"]["Response"][0]["PrecautionaryStatementCode"],
            "P999",
            "{reply:?}"
        );
        assert!(!notes.is_empty(), "{reply:?}");
    }
}

fn docx_text(extracted: &SdsRoot, lang: Language) -> String {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sds.docx");
    render_docx(extracted, &path, lang).unwrap();
    let mut archive = zip::ZipArchive::new(std::fs::File::open(path).unwrap()).unwrap();
    let mut xml = String::new();
    archive
        .by_name("word/document.xml")
        .unwrap()
        .read_to_string(&mut xml)
        .unwrap();
    xml
}

#[test]
fn docx_keeps_statements_composition_and_properties_in_every_language() {
    let extracted = sds(PROBLEM_SDS);
    for (lang, cas_header) in [
        (Language::Japanese, "CAS番号"),
        (Language::English, "CAS No."),
        (Language::ChineseSimplified, "CAS号"),
        (Language::ChineseTraditional, "CAS號"),
        (Language::Korean, "CAS 번호"),
    ] {
        let xml = docx_text(&extracted, lang);
        for needle in [
            cas_header,
            "H225",
            "P403+P235",
            "64-17-4",
            "架空化合物",
            "colourless",
            "See section 11.",
            "Mixture",
            "-95",
        ] {
            assert!(xml.contains(needle), "{lang:?}: {needle}");
        }
    }
}
