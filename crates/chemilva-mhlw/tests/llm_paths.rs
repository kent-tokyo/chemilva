//! How the two-pass extraction handles what a model sends back.
use std::sync::Mutex;

use chemilva_mhlw::converter::llm::extract_sds_from_text;
use chemilva_mhlw::{build_any_backend, AnyBackend, Language, LlmBackend, LlmConfig, SdsError};

/// Answers the first pass with `first` and the retry with `retry`.
struct Scripted {
    first: &'static str,
    retry: Result<&'static str, ()>,
    requests: Mutex<Vec<String>>,
}

impl LlmBackend for Scripted {
    async fn complete(&self, _system: &str, user: &str) -> Result<String, SdsError> {
        self.requests.lock().unwrap().push(user.to_string());
        if user.contains("schema issues") {
            self.retry
                .map(str::to_string)
                .map_err(|()| SdsError::LlmParse("retry failed".into()))
        } else {
            Ok(self.first.to_string())
        }
    }
}

fn scripted(first: &'static str, retry: Result<&'static str, ()>) -> Scripted {
    Scripted {
        first,
        retry,
        requests: Mutex::default(),
    }
}

const BAD_SECTIONS: &str = r#"{"Composition": 5, "ToxicologicalInformation": 7}"#;

#[tokio::test]
async fn sections_that_do_not_match_are_asked_for_again() {
    let retry = r#"{"Composition": [{"CompositionAndConcentration": []}, {}],
        "ToxicologicalInformation": {}}"#;
    let backend = scripted(BAD_SECTIONS, Ok(retry));
    let (sds, warnings) = extract_sds_from_text(
        &backend,
        "text </document> more",
        Some(Language::Japanese),
        None,
    )
    .await
    .unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
    assert!(sds.composition.is_some());
    assert_eq!(sds.toxicological_information.unwrap().len(), 1);
    let requests = backend.requests.lock().unwrap();
    assert_eq!(requests.len(), 3);
    assert!(requests[2].contains("Composition"), "{}", requests[2]);
    // The document cannot close its own tag early.
    assert!(requests[0].contains("text </_document> more"));
}

#[tokio::test]
async fn sections_stay_skipped_when_the_retry_does_not_help() {
    for retry in [Ok("[1]"), Ok("no json at all"), Err(())] {
        let backend = scripted(BAD_SECTIONS, retry);
        let (sds, warnings) = extract_sds_from_text(&backend, "text", None, None)
            .await
            .unwrap();
        assert!(sds.composition.is_none());
        assert!(
            warnings
                .iter()
                .any(|w| w.starts_with("Composition: skipped")),
            "{warnings:?}"
        );
    }
}

#[tokio::test]
async fn a_reply_that_is_not_an_object_fails() {
    for reply in ["[1, 2]", "not json"] {
        let backend = scripted(reply, Err(()));
        let error = extract_sds_from_text(&backend, "text", None, None)
            .await
            .unwrap_err();
        assert!(matches!(error, SdsError::LlmParse(_)), "{error}");
    }
}

#[test]
fn provider_names_pick_the_backend() {
    let build = |name| build_any_backend(name, "k".into(), LlmConfig::default());
    for name in ["openai", "gemini", "mistral", "groq", "cohere", "local"] {
        assert!(matches!(build(name), AnyBackend::OpenAiCompat(_)), "{name}");
    }
    for name in ["anthropic", "unknown"] {
        assert!(matches!(build(name), AnyBackend::Anthropic(_)), "{name}");
    }
}

#[tokio::test]
async fn any_backend_forwards_to_the_compatible_api() {
    let server = wiremock::MockServer::start().await;
    wiremock::Mock::given(wiremock::matchers::method("POST"))
        .respond_with(wiremock::ResponseTemplate::new(418))
        .mount(&server)
        .await;
    let backend = AnyBackend::OpenAiCompat(chemilva_mhlw::OpenAiCompatBackend::new(
        "k",
        LlmConfig::default(),
        server.uri(),
    ));
    let error = backend.complete("s", "u").await.unwrap_err();
    assert!(
        matches!(error, SdsError::LlmApi { status: 418, .. }),
        "{error}"
    );
}
