//! Providers, quality levels, render formats and argument errors of
//! `chemilva mhlw`. Requests go to a local server that stands in for the API.
use std::path::Path;
use std::process::{Command, Output};

use wiremock::matchers::method;
use wiremock::{Mock, MockServer, ResponseTemplate};

const SDS_JSON: &str =
    include_str!("fixtures/mhlw_golden/single_substance_ethanol.expected_official_sds.json");
const SOURCE: &str = "SAFETY DATA SHEET\n1. Identification\nProduct name: Pure Ethanol Reagent\n\
3. Composition\nEthanol CAS 64-17-5 100%\n";

fn command(args: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_chemilva"));
    command.arg("mhlw").args(args);
    for key in [
        "ANTHROPIC_API_KEY",
        "OPENAI_API_KEY",
        "MISTRAL_API_KEY",
        "GROQ_API_KEY",
        "COHERE_API_KEY",
        "GEMINI_API_KEY",
        "LOCAL_LLM_API_KEY",
    ] {
        command.env_remove(key);
    }
    command
}

fn run(args: &[&str]) -> Output {
    command(args).output().expect("run chemilva")
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn path(p: &Path) -> &str {
    p.to_str().unwrap()
}

async fn llm_server(content: &str) -> MockServer {
    let server = MockServer::start().await;
    let body = serde_json::json!({ "choices": [{ "message": { "content": content } }] });
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(200).set_body_json(body))
        .mount(&server)
        .await;
    server
}

/// The model each provider asks for when `--model` is not given.
#[tokio::test]
async fn each_compatible_provider_sends_its_default_model() {
    for (provider, env, model) in [
        ("openai", "OPENAI_API_KEY", "gpt-4o-mini"),
        ("mistral", "MISTRAL_API_KEY", "mistral-small-latest"),
        ("groq", "GROQ_API_KEY", "llama-3.3-70b-versatile"),
        ("cohere", "COHERE_API_KEY", "command-r-plus"),
        ("local", "", "llama3"),
    ] {
        let server = llm_server(SDS_JSON).await;
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("sds.txt");
        std::fs::write(&source, SOURCE).unwrap();
        let out = dir.path().join("out.json");
        let url = server.uri();
        let mut cmd = command(&[
            "to-json",
            "--input",
            path(&source),
            "--output",
            path(&out),
            "--provider",
            provider,
            "--base-url",
            &url,
        ]);
        if !env.is_empty() {
            cmd.env(env, "test-key-not-real");
        }
        let output = cmd.output().unwrap();
        assert!(output.status.success(), "{provider}: {}", stderr(&output));
        let requests = server.received_requests().await.unwrap();
        let body: serde_json::Value = serde_json::from_slice(&requests[0].body).unwrap();
        assert_eq!(body["model"], model, "{provider}");
    }
}

#[tokio::test]
async fn quality_levels_set_the_limits() {
    for (quality, limits) in [
        ("medium", "max_chars=30000, max_tokens=32768"),
        ("high", "max_chars=60000, max_tokens=32768"),
        ("max", "max_chars=120000, max_tokens=65536"),
    ] {
        let server = llm_server(SDS_JSON).await;
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("sds.txt");
        std::fs::write(&source, SOURCE).unwrap();
        let out = dir.path().join("out.json");
        let url = server.uri();
        let output = run(&[
            "to-json",
            "--input",
            path(&source),
            "--output",
            path(&out),
            "--quality",
            quality,
            "--provider",
            "local",
            "--base-url",
            &url,
        ]);
        assert!(output.status.success(), "{}", stderr(&output));
        assert!(stderr(&output).contains(limits), "{}", stderr(&output));
    }
}

#[test]
fn a_missing_key_names_the_variable_of_the_provider() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("sds.txt");
    std::fs::write(&source, SOURCE).unwrap();
    for (provider, env) in [
        ("openai", "OPENAI_API_KEY"),
        ("gemini", "GEMINI_API_KEY"),
        ("mistral", "MISTRAL_API_KEY"),
        ("groq", "GROQ_API_KEY"),
        ("cohere", "COHERE_API_KEY"),
    ] {
        let output = run(&[
            "to-json",
            "--input",
            path(&source),
            "--output",
            "x.json",
            "--provider",
            provider,
        ]);
        assert!(!output.status.success());
        assert!(stderr(&output).contains(env), "{}", stderr(&output));
    }
}

#[tokio::test]
async fn assist_writes_proposals_and_reports_failures() {
    let server = llm_server("[]").await;
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("sds.txt");
    std::fs::write(&source, "4. First-aid measures\nRinse with water.\n").unwrap();
    let out = dir.path().join("assist.json");
    let url = server.uri();
    let args = [
        "assist",
        "--source",
        path(&source),
        "--source-kind",
        "supplier-sds",
        "--section",
        "4",
        "--output",
        path(&out),
        "--provider",
        "local",
        "--base-url",
        &url,
    ];
    let output = run(&args);
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(out.exists());
    assert!(
        stderr(&output).contains("0 proposal(s)"),
        "{}",
        stderr(&output)
    );

    let missing = dir.path().join("missing.txt");
    let mut failed = args;
    failed[2] = path(&missing);
    assert!(!run(&failed).status.success());
}

#[test]
fn single_files_render_in_every_format() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("ethanol.json");
    std::fs::write(&input, SDS_JSON).unwrap();
    for format in ["docx", "html", "md", "txt", "xlsx", "pdf"] {
        let out = dir.path().join(format!("out.{format}"));
        for lang in [None, Some("en")] {
            let mut args = vec![
                "render",
                "--input",
                path(&input),
                "--output",
                path(&out),
                "--to",
                format,
            ];
            args.extend(lang.map(|l| ["--lang", l]).into_iter().flatten());
            let output = run(&args);
            // PDF needs a system CJK font; without one it must say so.
            if format == "pdf" && !output.status.success() {
                assert!(stderr(&output).contains("CJK font"), "{}", stderr(&output));
                continue;
            }
            assert!(output.status.success(), "{format}: {}", stderr(&output));
            assert!(std::fs::metadata(&out).unwrap().len() > 0, "{format}");
        }
    }
    let input_dir = dir.path().join("in");
    std::fs::create_dir(&input_dir).unwrap();
    std::fs::write(input_dir.join("a.json"), SDS_JSON).unwrap();
    let out_dir = dir.path().join("pdfs");
    let output = run(&[
        "render",
        "--input-dir",
        path(&input_dir),
        "--output-dir",
        path(&out_dir),
        "--to",
        "pdf",
    ]);
    // A folder render reports each failed file and still exits successfully.
    assert!(
        out_dir.join("a.pdf").exists() || stderr(&output).contains("CJK font"),
        "{}",
        stderr(&output)
    );

    // A template that is not a Word file fails, for one file and for a folder.
    let template = dir.path().join("bad.docx");
    std::fs::write(&template, "not a zip").unwrap();
    let out = dir.path().join("t.docx");
    let output = run(&[
        "render",
        "--input",
        path(&input),
        "--output",
        path(&out),
        "--to",
        "docx",
        "--template",
        path(&template),
    ]);
    assert!(!output.status.success());
    let output = run(&[
        "render",
        "--input-dir",
        path(&input_dir),
        "--output-dir",
        path(&out_dir),
        "--to",
        "docx",
        "--template",
        path(&template),
    ]);
    assert!(
        stderr(&output).contains("Done: 0 ok, 1 failed"),
        "{}",
        stderr(&output)
    );
}

#[test]
fn render_argument_errors_are_reported() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("ethanol.json");
    std::fs::write(&input, SDS_JSON).unwrap();
    for (args, expected) in [
        (vec!["render", "--to", "html"], "Specify either"),
        (
            vec!["render", "--input", path(&input), "--to", "html"],
            "--output required",
        ),
        (
            vec!["render", "--input-dir", path(dir.path()), "--to", "html"],
            "--output-dir required",
        ),
        (
            vec![
                "render",
                "--input",
                "no-such.json",
                "--output",
                "x.html",
                "--to",
                "html",
            ],
            "file stat failed",
        ),
    ] {
        let output = run(&args);
        assert!(!output.status.success(), "{args:?}");
        assert!(stderr(&output).contains(expected), "{}", stderr(&output));
    }
    let big = dir.path().join("big.json");
    std::fs::File::create(&big)
        .unwrap()
        .set_len(101 * 1024 * 1024)
        .unwrap();
    let output = run(&["validate", "--input", path(&big)]);
    assert!(stderr(&output).contains("too large"), "{}", stderr(&output));
}

#[test]
fn generate_rejects_other_extensions_and_reports_blocked_drafts() {
    let dir = tempfile::tempdir().unwrap();
    let text = dir.path().join("input.txt");
    std::fs::write(&text, "x").unwrap();
    let out = dir.path().join("out");
    let output = run(&[
        "generate",
        "--input",
        path(&text),
        "--output-dir",
        path(&out),
    ]);
    assert!(stderr(&output).contains("unsupported input extension"));

    let yaml = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/mhlw_golden/blocked_invalid_cas.yaml"
    );
    let args = ["generate", "--input", yaml, "--output-dir", path(&out)];
    let output = run(&args);
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(stderr(&output).contains("Release status: BLOCKED"));
    let output = run(&args);
    assert!(
        stderr(&output).contains("already exists"),
        "{}",
        stderr(&output)
    );
    let strict = [&args[..], &["--force", "--strict"]].concat();
    assert_eq!(run(&strict).status.code(), Some(1));
}

#[tokio::test]
async fn every_language_and_country_choice_is_accepted() {
    let server = llm_server(SDS_JSON).await;
    let url = format!("{}/v1/chat/completions", server.uri());
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("sds.txt");
    std::fs::write(&source, SOURCE).unwrap();
    for (lang, country) in [
        ("zh-cn", "cn"),
        ("zh-tw", "tw"),
        ("ko", "kr"),
        ("en", "eu"),
        ("en", "us"),
        ("ja", "jp"),
    ] {
        let out = dir.path().join(format!("{lang}-{country}.json"));
        let output = run(&[
            "to-json",
            "--input",
            path(&source),
            "--output",
            path(&out),
            "--lang",
            lang,
            "--country",
            country,
            "--provider",
            "local",
            "--base-url",
            &url,
        ]);
        assert!(
            output.status.success(),
            "{lang} {country}: {}",
            stderr(&output)
        );
        assert!(out.exists(), "{lang} {country}");
    }
}

#[test]
fn a_sheet_in_another_language_is_named_by_its_titles() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("sds.txt");
    let german = (1..=5)
        .map(|n| {
            chemilva_ghs::sds_heading(&n.to_string(), "de")
                .unwrap()
                .unwrap()
        })
        .collect::<Vec<_>>()
        .join("\n");
    std::fs::write(&source, german).unwrap();
    let output = run(&["detect-lang", "--input", path(&source)]);
    assert!(output.status.success(), "{}", stderr(&output));
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    assert!(stdout.contains("section titles (de)"), "{stdout}");
}
