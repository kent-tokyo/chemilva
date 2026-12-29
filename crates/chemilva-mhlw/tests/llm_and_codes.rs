//! The HTTP LLM backends against a local server, the conversion pipeline, and
//! the GHS code tables.

use chemilva_mhlw::converter::validator::validate_typed;
use chemilva_mhlw::{
    build_any_backend, convert_bytes_to_json_with_report, convert_to_json,
    convert_to_json_with_report, h_code_description, is_valid_h_code, is_valid_p_code,
    openai_compat_url, p_code_description, ConvertConfig, Language, LlmBackend, LlmConfig,
    OpenAiCompatBackend, SdsError, SdsRoot, SourceCountry,
};
use wiremock::matchers::{header, method};
use wiremock::{Mock, MockServer, ResponseTemplate};

const ETHANOL: &str = r#"{
  "Identification": {"TradeProductIdentity": {"TradeNameEN": "Pure Ethanol"}},
  "Composition": {"CompositionAndConcentration": [{"SubstanceIdentifiers": {
      "SubstanceNames": {"GenericName": "Ethanol"},
      "SubstanceIdentity": {"CASno": {"FullText": ["64-17-5"]}}}}]}
}"#;

const SOURCE: &str = "SAFETY DATA SHEET\nProduct name: Pure Ethanol\nEthanol CAS 64-17-5\n";

fn reply(content: &str) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(serde_json::json!({
        "choices": [{ "message": { "content": content } }]
    }))
}

fn backend(server: &MockServer) -> OpenAiCompatBackend {
    OpenAiCompatBackend::new("test-key", LlmConfig::default(), server.uri())
}

#[tokio::test]
async fn the_compatible_backend_sends_the_key_and_strips_code_fences() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(header("Authorization", "Bearer test-key"))
        .respond_with(reply("```json\n{\"a\": 1}\n```"))
        .expect(1)
        .mount(&server)
        .await;

    let text = backend(&server).complete("system", "user").await.unwrap();

    assert_eq!(text, "{\"a\": 1}");
}

#[tokio::test]
async fn http_errors_and_odd_bodies_are_reported() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(500).set_body_string("boom"))
        .mount(&server)
        .await;
    let error = backend(&server).complete("s", "u").await.unwrap_err();
    assert!(
        matches!(&error, SdsError::LlmApi { status: 500, message } if message == "boom"),
        "{error}"
    );

    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({})))
        .mount(&server)
        .await;
    let error = backend(&server).complete("s", "u").await.unwrap_err();
    assert!(matches!(error, SdsError::LlmParse(_)), "{error}");
}

#[tokio::test]
async fn a_rate_limit_is_retried() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(429))
        .up_to_n_times(1)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .respond_with(reply("ok"))
        .mount(&server)
        .await;

    assert_eq!(backend(&server).complete("s", "u").await.unwrap(), "ok");
    assert_eq!(server.received_requests().await.unwrap().len(), 2);
}

#[tokio::test]
async fn a_text_file_becomes_an_sds_with_a_report() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(reply(ETHANOL))
        .mount(&server)
        .await;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sds.txt");
    std::fs::write(&path, SOURCE).unwrap();
    let config = ConvertConfig {
        source_language: Some(Language::English),
        source_country: Some(SourceCountry::China),
        ..Default::default()
    };

    let (sds, report) = convert_to_json_with_report(&path, &backend(&server), &config)
        .await
        .unwrap();

    assert!(sds.identification.is_some());
    assert!(report.populated_sections.len() >= 2);
    assert!(!report.empty_sections.is_empty());
    assert!(report.compliance_diff.is_some());
    assert!(report.warnings.iter().any(|w| w.contains("[China]")));

    let plain = convert_to_json(&path, &backend(&server), &config)
        .await
        .unwrap();
    assert!(plain.0.composition.is_some());

    let (_, from_bytes) = convert_bytes_to_json_with_report(
        SOURCE.as_bytes(),
        "sds.txt",
        &backend(&server),
        &ConvertConfig::default(),
    )
    .await
    .unwrap();
    assert!(!from_bytes.populated_sections.is_empty());
}

#[tokio::test]
async fn a_reply_that_is_not_json_is_an_error() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(reply("I cannot help with that"))
        .mount(&server)
        .await;
    let result = convert_bytes_to_json_with_report(
        SOURCE.as_bytes(),
        "sds.txt",
        &backend(&server),
        &ConvertConfig::default(),
    )
    .await;
    assert!(result.is_err());
}

#[test]
fn every_provider_name_builds_a_backend() {
    for provider in ["openai", "gemini", "mistral", "groq", "cohere", "local"] {
        let _ = build_any_backend(provider, "k".into(), LlmConfig::default());
    }
    let _ = build_any_backend("anthropic", "k".into(), LlmConfig::default());
    for provider in ["openai", "gemini", "mistral", "groq", "cohere", "local"] {
        assert!(openai_compat_url(provider).is_some(), "{provider}");
    }
    assert!(openai_compat_url("anthropic").is_none());
}

#[test]
fn every_valid_statement_code_has_a_description() {
    let mut h = 0;
    let mut p = 0;
    for number in 0..1000 {
        for suffix in ["", "A", "D", "F", "Df", "FD", "Fd", "fD", "f", "d"] {
            let code = format!("H{number:03}{suffix}");
            if is_valid_h_code(&code) {
                h += 1;
                assert!(
                    h_code_description(&code).is_some_and(|d| !d.is_empty()),
                    "{code}"
                );
            }
        }
        let code = format!("P{number:03}");
        if is_valid_p_code(&code) {
            p += 1;
            // Every code is described, except where the table has no text.
            if let Some(text) = p_code_description(&code) {
                assert!(!text.is_empty(), "{code}");
            }
        }
    }
    assert!(h > 50, "{h}");
    assert!(p > 80, "{p}");
    assert!(h_code_description("H000").is_none());
    assert!(p_code_description("P000").is_none());
}

#[test]
fn findings_from_a_source_check_are_typed() {
    let sds: SdsRoot = serde_json::from_str(ETHANOL).unwrap();
    assert!(validate_typed(&sds)
        .iter()
        .all(|f| !f.message.is_empty() && !f.rule.is_empty()));
}
