//! Error paths and less used options of the offline `chemilva` commands.
use std::{
    io::Write,
    path::Path,
    process::{Command, Output, Stdio},
};

const AS_OF: &str = "2026-12-27";

fn input(name: &str) -> String {
    format!(
        "{}/../../tests/chemilva/inputs/{name}",
        env!("CARGO_MANIFEST_DIR")
    )
}

fn run_with(args: &[&str], stdin: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_chemilva"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // Argument errors exit before reading, so a broken pipe is expected there.
    let _ = child.stdin.take().unwrap().write_all(stdin.as_bytes());
    child.wait_with_output().unwrap()
}

fn run(args: &[&str]) -> Output {
    run_with(args, "")
}

fn json(output: &Output) -> serde_json::Value {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

fn lines(output: &Output) -> Vec<serde_json::Value> {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect()
}

fn fails(output: &Output, expected: &str) {
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains(expected), "{stderr}");
}

#[test]
fn ghs_answers_single_and_batch_queries() {
    let catalog = input("synthetic-catalog.json");
    let base = [
        "ghs",
        "--catalog",
        &catalog,
        "--jurisdiction",
        "TEST",
        "--as-of",
        AS_OF,
    ];
    let with = |extra: &[&str]| -> Vec<String> {
        base.iter().chain(extra).map(|s| s.to_string()).collect()
    };
    let run = |args: Vec<String>| run(&args.iter().map(String::as_str).collect::<Vec<_>>());
    let run_with = |args: Vec<String>, stdin: &str| {
        run_with(&args.iter().map(String::as_str).collect::<Vec<_>>(), stdin)
    };

    let by_cas = json(&run(with(&["--cas", "9999999-99-5"])));
    let by_name = json(&run(with(&["--name", "Synthetic QA material"])));
    assert!(by_cas.to_string().contains("synthetic-A"));
    assert!(by_name.to_string().contains("synthetic-A"));

    let batch = run_with(
        with(&["--input", "-"]),
        "{\"cas\":\"9999999-99-5\"}\nnot json\n",
    );
    let rows = lines(&batch);
    assert_eq!(rows.len(), 2);
    assert!(rows[0]["result"].is_object());
    assert!(rows[1]["error"].is_string());

    let dir = tempfile::tempdir().unwrap();
    let queries = dir.path().join("q.jsonl");
    std::fs::write(&queries, "{\"name\":\"Synthetic QA material\"}\n").unwrap();
    let rows = lines(&run(with(&["--input", queries.to_str().unwrap()])));
    assert!(rows[0]["result"].to_string().contains("synthetic-A"));

    fails(&run(with(&["--input", "no-such-file"])), "No such file");
}

#[test]
fn ghs_reports_an_unreadable_or_invalid_catalog() {
    let dir = tempfile::tempdir().unwrap();
    let bad = dir.path().join("bad.json");
    std::fs::write(&bad, "[{}]").unwrap();
    let args = |catalog: &str| {
        run(&[
            "ghs",
            "--catalog",
            catalog,
            "--cas",
            "71-43-2",
            "--as-of",
            AS_OF,
        ])
    };
    fails(&args("no-such-file"), "No such file");
    fails(&args(bad.to_str().unwrap()), "chemilva:");
}

#[test]
fn mixture_uses_a_local_rule_set_and_rejects_bad_input() {
    let mixture = input("synthetic-mixture.json");
    let rules = input("synthetic-rules.json");
    let local = json(&run(&[
        "mixture", &mixture, "--as-of", AS_OF, "--rules", &rules,
    ]));
    assert!(local.to_string().contains("qa-rule"));

    let bundled = json(&run(&["mixture", &mixture, "--as-of", AS_OF]));
    assert!(!bundled.to_string().contains("qa-rule"));

    fails(
        &run_with(&["mixture", "-", "--as-of", AS_OF], "{"),
        "chemilva:",
    );
    fails(
        &run(&[
            "mixture",
            &mixture,
            "--as-of",
            AS_OF,
            "--rules",
            "no-such-file",
        ]),
        "no-such-file",
    );
    fails(
        &run(&["mixture", "no-such-file", "--as-of", AS_OF]),
        "read no-such-file",
    );
}

#[test]
fn regulatory_looks_up_codes_batches_and_snapshots() {
    let law = |extra: &[&str]| {
        run(&[
            &["regulatory", "--law", "jp_ishl", "--as-of", AS_OF][..],
            extra,
        ]
        .concat())
    };
    let code = law(&["--code", "1", "--namespace", "no-such-namespace"]);
    let labelled = law(&[
        "--code",
        "1",
        "--namespace",
        "no-such-namespace",
        "--lang",
        "en",
    ]);
    assert_eq!(code.status.success(), labelled.status.success());
    if code.status.success() {
        assert!(json(&labelled)["labels"].is_object());
    }

    fails(
        &law(&["--cas", "71-43-2", "--jurisdiction", "EU"]),
        "--jurisdiction conflicts with --law",
    );
    fails(
        &law(&["--cas", "71-43-2", "--registry", "no-such-file"]),
        "No such file",
    );
    fails(
        &run(&[
            "regulatory",
            "--law",
            "nope",
            "--cas",
            "71-43-2",
            "--as-of",
            AS_OF,
        ]),
        "chemilva:",
    );
    fails(
        &run(&[
            "regulatory",
            "--cas",
            "71-43-2",
            "--as-of",
            AS_OF,
            "--snapshot",
            "no-such-file",
        ]),
        "No such file",
    );

    let dir = tempfile::tempdir().unwrap();
    let bad = dir.path().join("bad.json");
    std::fs::write(&bad, "[{}]").unwrap();
    let bad = bad.to_str().unwrap();
    fails(&law(&["--cas", "71-43-2", "--registry", bad]), "chemilva:");
    fails(
        &run(&[
            "regulatory",
            "--cas",
            "71-43-2",
            "--as-of",
            AS_OF,
            "--snapshot",
            bad,
        ]),
        "chemilva:",
    );

    let rows = lines(&run_with(
        &[
            "regulatory",
            "--input",
            "-",
            "--as-of",
            AS_OF,
            "--lang",
            "ja",
        ],
        "{\"cas\":\"71-43-2\"}\n{\"name\":\"ベンゼン\"}\n\n",
    ));
    assert_eq!(rows.len(), 3);
    assert!(rows[0]["result"]["labels"]["status"].is_string());
    assert!(rows[2]["error"].is_string());

    let rows = lines(&run_with(
        &[
            "regulatory",
            "--law",
            "jp_ishl",
            "--input",
            "-",
            "--as-of",
            AS_OF,
        ],
        "{\"cas\":\"71-43-2\"}\n",
    ));
    assert_eq!(rows[0]["line"], 1);
    assert!(rows[0]["result"].is_object());

    let long = format!("{{\"name\":\"{}\"}}\n", "a".repeat(1024 * 1024 + 1));
    fails(
        &run_with(&["regulatory", "--input", "-", "--as-of", AS_OF], &long),
        "exceeds 1 MiB",
    );
}

fn sds_fixture() -> String {
    format!(
        "{}/../chemilva-sds/tests/fixtures/synthetic-sds.json",
        env!("CARGO_MANIFEST_DIR")
    )
}

#[test]
fn sds_screens_and_reports_us_transport() {
    let sds = sds_fixture();
    let report = json(&run(&["sds", &sds, "--screen", "--as-of", AS_OF]));
    assert!(report.is_object());
    let labelled = json(&run(&[
        "sds", &sds, "--screen", "--as-of", AS_OF, "--lang", "en",
    ]));
    assert!(labelled["law_labels"].is_object());
    assert!(json(&run(&["sds", &sds, "--us49"])).is_object());
    fails(
        &run(&["sds", &sds, "--screen", "--as-of", "not-a-date"]),
        "chemilva:",
    );
    fails(&run(&["sds", "no-such-file", "--us49"]), "no-such-file");
}

#[test]
fn sds_exchange_format_round_trips_and_checks_statements() {
    let sds = sds_fixture();
    let written = run(&["sds", &sds, "--to-mhlw"]);
    let exchange = json(&written);
    assert!(String::from_utf8_lossy(&written.stderr).contains("not_written"));
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("x.json");
    std::fs::write(&path, exchange.to_string()).unwrap();
    let path = path.to_str().unwrap();

    let back = run(&["sds", path, "--from-mhlw"]);
    assert_eq!(json(&back)["sections"].as_array().unwrap().len(), 16);
    assert!(String::from_utf8_lossy(&back.stderr).contains("text_only"));
    let source = dir.path().join("source.json");
    std::fs::write(&source, "{").unwrap();
    fails(
        &run(&[
            "sds",
            path,
            "--from-mhlw",
            "--source",
            source.to_str().unwrap(),
        ]),
        "chemilva:",
    );

    assert!(json(&run(&["sds", path, "--check-statements", "en"])).is_array());
    let filled = json(&run(&["sds", path, "--fill-statements", "en"]));
    assert!(filled.is_object());
    fails(
        &run(&["sds", path, "--check-statements", "xx"]),
        "chemilva:",
    );
    fails(&run(&["sds", path, "--fill-statements", "xx"]), "chemilva:");
}

#[test]
fn sds_impact_lists_changes_then_affected_documents() {
    let registry = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../chemilva-regulatory/data/registry"
    );
    let snapshot = std::fs::read_dir(registry)
        .unwrap()
        .map(|e| e.unwrap().path())
        .find(|p| p.extension().is_some_and(|e| e == "json") && is_snapshot_array(p));
    let dir = tempfile::tempdir().unwrap();
    let empty = dir.path().join("empty.json");
    std::fs::write(&empty, "[]").unwrap();
    let current = snapshot.unwrap_or_else(|| empty.clone());
    let current = current.to_str().unwrap();
    let empty = empty.to_str().unwrap();

    let doc: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(sds_fixture()).unwrap()).unwrap();
    let out = run_with(
        &["sds", "-", "--impact", empty, current],
        &format!("{doc}\n\nnot json\n"),
    );
    fails(&out, "some SDS lines could not be read");
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.lines().next().unwrap().contains("changes"),
        "{stdout}"
    );
    assert!(stdout.contains("\"line\":3"), "{stdout}");

    let file = dir.path().join("docs.jsonl");
    std::fs::write(&file, format!("{doc}\n")).unwrap();
    let ok = run(&["sds", file.to_str().unwrap(), "--impact", empty, current]);
    assert!(
        ok.status.success(),
        "{}",
        String::from_utf8_lossy(&ok.stderr)
    );
    fails(
        &run(&["sds", "no-such-file", "--impact", empty, current]),
        "No such file",
    );
}

fn is_snapshot_array(path: &Path) -> bool {
    std::fs::read_to_string(path).is_ok_and(|t| t.trim_start().starts_with('['))
}

#[test]
fn oversized_input_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let big = dir.path().join("big.json");
    std::fs::File::create(&big)
        .unwrap()
        .set_len(65 * 1024 * 1024)
        .unwrap();
    fails(
        &run(&["sds", big.to_str().unwrap()]),
        "input exceeds --max-input-bytes",
    );
}

#[test]
fn statement_prints_texts_headings_and_detects_the_language() {
    let out = json(&run(&[
        "statement",
        "H225",
        "P210",
        "--lang",
        "EN",
        "--heading",
        "2",
    ]));
    assert_eq!(out["lang"], "en");
    assert!(
        out["statements"]["H225"]
            .as_str()
            .unwrap()
            .contains("flammable")
    );
    assert!(out["headings"]["2"].is_string());
    assert!(out["signal_words"]["danger"].is_string());

    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("sds.txt");
    std::fs::write(
        &file,
        format!("{}\n", out["headings"]["2"].as_str().unwrap()),
    )
    .unwrap();
    let file = file.to_str().unwrap();
    let checked = json(&run(&[
        "statement",
        "--lang",
        "en",
        "--check-headings",
        file,
    ]));
    assert!(checked.is_object() || checked.is_array(), "{checked}");
    let detected = json(&run(&["statement", "--detect-language", file]));
    assert!(detected.get("lang").is_some(), "{detected}");

    fails(&run(&["statement", "H225", "--lang", "xx"]), "chemilva:");
    fails(&run_with(&["statement", "--label", "-"], "{"), "chemilva:");
    let label = json(&run_with(
        &["statement", "--label", "-"],
        r#"{"classifications": [], "hazard_statements": ["H225"],
            "precautionary_statements": ["P210"], "languages": ["en"], "rules": "clp"}"#,
    ));
    assert!(label.to_string().contains("H225"), "{label}");
}

#[test]
fn regulatory_codes_screens_and_statements_in_other_shapes() {
    // A code lookup, plain and with labels.
    let code = [
        "regulatory",
        "--law",
        "jp_ishl",
        "--namespace",
        "entry_number",
        "--code",
        "1",
        "--as-of",
        AS_OF,
    ];
    let plain = json(&run(&code));
    let labelled = json(&run(&[&code[..], &["--lang", "en"]].concat()));
    assert!(plain.get("labels").is_none(), "{plain}");
    assert!(labelled.to_string().contains("labels"), "{labelled}");

    // Screening names the laws it mentions in the chosen language.
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sds.json");
    let mut sds: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(sds_fixture()).unwrap()).unwrap();
    sds["composition"]["components"][0]["cas"] = "71-43-2".into();
    sds["composition"]["components"][0]["name"] = "ベンゼン".into();
    std::fs::write(&path, sds.to_string()).unwrap();
    let path = path.to_str().unwrap();
    let report = json(&run(&[
        "sds", path, "--screen", "--as-of", AS_OF, "--lang", "en",
    ]));
    assert!(
        report["law_labels"]
            .as_object()
            .is_some_and(|m| !m.is_empty()),
        "{report}"
    );
    let out = run(&["sds", path, "--detailed", "--strict"]);
    assert_eq!(out.status.code(), Some(2), "{out:?}");

    // A statement the publisher leaves blank is named for the user to fill in.
    let exchange = dir.path().join("x.json");
    let body = serde_json::json!({"HazardIdentification": {"HazardLabelling": {
        "PrecautionaryStatements": {"Response": [{"PrecautionaryStatementCode": "P321"}]}}}});
    std::fs::write(&exchange, body.to_string()).unwrap();
    let filled = run(&["sds", exchange.to_str().unwrap(), "--fill-statements", "en"]);
    assert!(filled.status.success(), "{filled:?}");
    let err = String::from_utf8_lossy(&filled.stderr).into_owned();
    assert!(err.contains("to complete by hand: P321"), "{err}");
}
