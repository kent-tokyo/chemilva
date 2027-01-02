//! `chemilva mhlw` commands that convert, batch and score files, run against a
//! local server that stands in for the LLM API.

use std::path::Path;
use std::process::{Command, Output};

use wiremock::matchers::method;
use wiremock::{Mock, MockServer, ResponseTemplate};

const SDS_JSON: &str =
    include_str!("fixtures/mhlw_golden/single_substance_ethanol.expected_official_sds.json");

const SOURCE: &str = "SAFETY DATA SHEET\n1. Identification\nProduct name: Pure Ethanol Reagent\n\
3. Composition\nEthanol CAS 64-17-5 100%\nH225 Highly flammable liquid and vapour. P210\n\
UN1170\n";

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_chemilva"))
        .arg("mhlw")
        .args(args)
        .env_remove("ANTHROPIC_API_KEY")
        .env_remove("OPENAI_API_KEY")
        .output()
        .expect("run chemilva")
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn path(p: &Path) -> &str {
    p.to_str().unwrap()
}

/// A server that answers every request with `content` as the model's reply.
async fn llm_server(content: &str) -> MockServer {
    let server = MockServer::start().await;
    let body = serde_json::json!({ "choices": [{ "message": { "content": content } }] });
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(200).set_body_json(body))
        .mount(&server)
        .await;
    server
}

fn llm_args(url: &str) -> [&str; 8] {
    [
        "--provider",
        "openai",
        "--base-url",
        url,
        "--api-key",
        "test-key-not-real",
        "--model",
        "test-model",
    ]
}

#[tokio::test]
async fn to_json_writes_the_json_and_its_reports() {
    let server = llm_server(SDS_JSON).await;
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("sds.txt");
    let out = dir.path().join("out.json");
    std::fs::write(&source, SOURCE).unwrap();
    let url = server.uri();
    let mut args = vec![
        "to-json",
        "--input",
        path(&source),
        "--output",
        path(&out),
        "--country",
        "jp",
        "--quality",
        "low",
        "--correct",
    ];
    args.extend(llm_args(&url));

    let output = run(&args);

    assert!(output.status.success(), "{}", stderr(&output));
    let written: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).unwrap()).unwrap();
    assert_eq!(
        written["Identification"]["TradeProductIdentity"]["TradeNameJP"],
        "Pure Ethanol Reagent"
    );
    assert!(dir.path().join("out_report.json").exists());
    assert!(dir.path().join("out_compliance_jp.json").exists());
    let log = stderr(&output);
    assert!(log.contains("Quality: low"), "{log}");
    assert!(log.contains("Compliance diff:"), "{log}");
}

#[tokio::test]
async fn to_json_suggested_name_renames_the_output() {
    let server = llm_server(SDS_JSON).await;
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("sds.txt");
    let out = dir.path().join("out.json");
    std::fs::write(&source, SOURCE).unwrap();
    let url = server.uri();
    let mut args = vec![
        "to-json",
        "--input",
        path(&source),
        "--output",
        path(&out),
        "--lang",
        "en",
        "--suggested-name",
    ];
    args.extend(llm_args(&url));

    let output = run(&args);

    assert!(output.status.success(), "{}", stderr(&output));
    assert!(!out.exists(), "the file should have been renamed");
    let renamed = std::fs::read_dir(dir.path())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .find(|n| n.starts_with("SDS_") && !n.contains("_report"));
    assert!(renamed.is_some(), "{}", stderr(&output));
}

#[tokio::test]
async fn to_json_converts_a_folder_and_counts_failures() {
    let server = llm_server(SDS_JSON).await;
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("in");
    let out = dir.path().join("out");
    std::fs::create_dir(&input).unwrap();
    std::fs::write(input.join("good.txt"), SOURCE).unwrap();
    std::fs::write(input.join("broken.docx"), "not a zip").unwrap();
    let url = server.uri();
    let mut args = vec![
        "to-json",
        "--input-dir",
        path(&input),
        "--output-dir",
        path(&out),
    ];
    args.extend(llm_args(&url));

    let output = run(&args);

    assert!(output.status.success(), "{}", stderr(&output));
    assert!(out.join("good.json").exists());
    assert!(!out.join("broken.json").exists());
    assert!(stderr(&output).contains("Done: 1 ok, 1 failed"));
}

#[test]
fn to_json_argument_errors_are_reported() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("sds.txt");
    std::fs::write(&source, SOURCE).unwrap();
    let empty = dir.path().join("empty");
    std::fs::create_dir(&empty).unwrap();
    let url = "http://127.0.0.1:1";
    for (mut args, expected) in [
        (vec!["to-json"], "Specify either --input or --input-dir"),
        (
            vec!["to-json", "--input", path(&source)],
            "--output required",
        ),
        (
            vec!["to-json", "--input-dir", path(&empty)],
            "--output-dir required",
        ),
    ] {
        args.extend(llm_args(url));
        let output = run(&args);
        assert!(!output.status.success(), "{args:?}");
        assert!(stderr(&output).contains(expected), "{}", stderr(&output));
    }
    let mut args = vec![
        "to-json",
        "--input-dir",
        path(&empty),
        "--output-dir",
        path(&empty),
    ];
    args.extend(llm_args(url));
    assert!(stderr(&run(&args)).contains("No files found"));

    let output = run(&["to-json", "--input", path(&source), "--output", "x.json"]);
    assert!(!output.status.success());
    assert!(stderr(&output).contains("Set --api-key or ANTHROPIC_API_KEY"));
}

#[tokio::test]
async fn to_json_reports_an_api_error() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(401).set_body_string("bad key"))
        .mount(&server)
        .await;
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("sds.txt");
    let out = dir.path().join("out.json");
    std::fs::write(&source, SOURCE).unwrap();
    let url = server.uri();
    let mut args = vec!["to-json", "--input", path(&source), "--output", path(&out)];
    args.extend(llm_args(&url));

    let output = run(&args);

    assert!(!output.status.success());
    assert!(!out.exists());
    assert!(stderr(&output).contains("401"), "{}", stderr(&output));
}

#[tokio::test]
async fn eval_corpus_scores_each_file_and_writes_summaries() {
    let server = llm_server(SDS_JSON).await;
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("corpus");
    let out = dir.path().join("eval");
    std::fs::create_dir(&input).unwrap();
    std::fs::write(input.join("good.txt"), SOURCE).unwrap();
    std::fs::write(input.join("broken.docx"), "not a zip").unwrap();
    let url = server.uri();
    let mut args = vec![
        "eval-corpus",
        "--input-dir",
        path(&input),
        "--output-dir",
        path(&out),
        "--jobs",
        "2",
    ];
    args.extend(llm_args(&url));

    let output = run(&args);

    assert!(output.status.success(), "{}", stderr(&output));
    assert!(stderr(&output).contains("eval-corpus done: 1 ok, 1 failed"));
    let summary: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(out.join("summary.json")).unwrap()).unwrap();
    assert_eq!(summary["total_files"], 1);
    let report = std::fs::read_to_string(out.join("validation_reports/good_qc.jsonl")).unwrap();
    let report: serde_json::Value = serde_json::from_str(&report).unwrap();
    assert_eq!(report["file"], "good.json");
    assert_eq!(report["lang"], "en");
    assert_eq!(report["high"], 6);
    assert_eq!(summary["total_high"], 6);
    assert_eq!(summary["total_medium"], report["med"]);
    let by_rule = std::fs::read_to_string(out.join("failures_by_rule.csv")).unwrap();
    assert!(by_rule.contains("S5-EMPTY,HIGH,1,1"), "{by_rule}");
    assert_eq!(summary["avg_cas_coverage"], 1.0);
    let manifest = std::fs::read_to_string(out.join("manifest.jsonl")).unwrap();
    assert_eq!(manifest.lines().count(), 2);
    for file in [
        "summary.md",
        "generated_json/good.json",
        "extracted_text/good.txt",
    ] {
        assert!(out.join(file).exists(), "{file}");
    }

    // The same findings fail the run in strict mode.
    args.push("--strict-mhlw");
    let output = run(&args);
    assert!(!output.status.success());
    assert!(stderr(&output).contains("HIGH/CRIT findings present"));
}

#[tokio::test]
async fn eval_corpus_limits_files() {
    let server = llm_server(SDS_JSON).await;
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("eval");
    std::fs::write(dir.path().join("a.txt"), SOURCE).unwrap();
    std::fs::write(dir.path().join("b.txt"), SOURCE).unwrap();
    let url = server.uri();
    let mut args = vec![
        "eval-corpus",
        "--input-dir",
        path(dir.path()),
        "--output-dir",
        path(&out),
        "--max-files",
        "1",
    ];
    args.extend(llm_args(&url));

    let output = run(&args);

    assert!(output.status.success(), "{}", stderr(&output));
    assert!(stderr(&output).contains("eval-corpus: 1 files"));
    assert!(out.join("summary.json").exists());
}

#[test]
fn eval_corpus_of_an_empty_folder_says_so() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("eval");
    let mut args = vec![
        "eval-corpus",
        "--input-dir",
        path(dir.path()),
        "--output-dir",
        path(&out),
    ];
    args.extend(llm_args("http://127.0.0.1:1"));
    let output = run(&args);
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(stderr(&output).contains("No SDS files found"));
}

#[test]
fn extract_text_and_detect_lang_read_a_local_file() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("sds.txt");
    std::fs::write(
        &source,
        "安全データシート\n製品名: エタノール\n危険有害性の要約\n",
    )
    .unwrap();
    let out = dir.path().join("text.txt");

    let printed = run(&["extract-text", "--input", path(&source)]);
    assert!(String::from_utf8_lossy(&printed.stdout).contains("製品名: エタノール"));

    let saved = run(&[
        "extract-text",
        "--input",
        path(&source),
        "--output",
        path(&out),
    ]);
    assert!(saved.status.success(), "{}", stderr(&saved));
    assert!(
        std::fs::read_to_string(&out)
            .unwrap()
            .contains("エタノール")
    );

    let detected = run(&["detect-lang", "--input", path(&source)]);
    assert!(String::from_utf8_lossy(&detected.stdout).contains("(ja"));
}

#[test]
fn a_document_that_cannot_be_read_has_no_language() {
    let dir = tempfile::tempdir().unwrap();
    let broken = dir.path().join("broken.docx");
    std::fs::write(&broken, "not a zip").unwrap();
    let output = run(&["detect-lang", "--input", path(&broken)]);
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
}

#[test]
fn private_urls_are_refused() {
    for command in ["extract-text", "detect-lang"] {
        let output = run(&[command, "--input", "http://127.0.0.1:1/sds"]);
        assert!(!output.status.success(), "{command}");
    }
}

#[test]
fn validate_reports_findings_as_text_and_json() {
    let dir = tempfile::tempdir().unwrap();
    let empty = dir.path().join("empty.json");
    std::fs::write(&empty, "{}").unwrap();

    let text = run(&["validate", "--input", path(&empty)]);
    // Any finding fails the plain run.
    assert_eq!(text.status.code(), Some(1));
    assert!(stderr(&text).contains("WARN:"));

    let json = run(&["validate", "--input", path(&empty), "--json"]);
    let found: serde_json::Value = serde_json::from_slice(&json.stdout).unwrap();
    assert!(!found.as_array().unwrap().is_empty());

    // Strict mode fails only on HIGH or CRIT findings.
    let strict = run(&["validate", "--input", path(&empty), "--strict-mhlw"]);
    assert_eq!(strict.status.code(), Some(0));
    let unnamed = dir.path().join("unnamed.json");
    let without_name = SDS_JSON.replace(r#""GenericName": "Ethanol""#, "");
    std::fs::write(&unnamed, without_name).unwrap();
    let strict = run(&["validate", "--input", path(&unnamed), "--strict-mhlw"]);
    assert_eq!(strict.status.code(), Some(1), "{}", stderr(&strict));
    assert!(stderr(&strict).contains("S3-CAS-WITHOUT-NAME"));
}

#[test]
fn render_converts_a_folder_in_every_format() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("in");
    std::fs::create_dir(&input).unwrap();
    std::fs::write(input.join("ethanol.json"), SDS_JSON).unwrap();
    std::fs::write(input.join("broken.json"), "not json").unwrap();

    for format in ["docx", "html", "md", "txt", "xlsx"] {
        let out = dir.path().join(format);
        let output = run(&[
            "render",
            "--input-dir",
            path(&input),
            "--output-dir",
            path(&out),
            "--to",
            format,
        ]);
        assert!(output.status.success(), "{format}: {}", stderr(&output));
        assert!(out.join(format!("ethanol.{format}")).exists(), "{format}");
        assert!(stderr(&output).contains("Done: 1 ok, 1 failed"), "{format}");
    }

    let empty = dir.path().join("empty");
    std::fs::create_dir(&empty).unwrap();
    let output = run(&[
        "render",
        "--input-dir",
        path(&empty),
        "--output-dir",
        path(&empty),
        "--to",
        "html",
    ]);
    assert!(stderr(&output).contains("No .json files found"));
}
