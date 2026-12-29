//! Exit statuses of the `chemilva` binary. Output equivalence with the legacy
//! CLI is checked by `scripts/checks/check_chemilva_parity.py`.
use std::{
    io::Write,
    process::{Command, Output, Stdio},
};

fn run(args: &[&str], stdin: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_chemilva"))
        .args(args)
        .current_dir(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/chemilva/inputs"
        ))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // Argument errors exit before reading, so a broken pipe is expected there.
    let _ = child.stdin.take().unwrap().write_all(stdin.as_bytes());
    child.wait_with_output().unwrap()
}

fn status(args: &[&str], stdin: &str) -> i32 {
    run(args, stdin).status.code().unwrap()
}

#[test]
fn detailed_exit_statuses_are_distinct() {
    let doc = include_str!("../../../tests/chemilva/inputs/synthetic-sds.json");
    let mut claimed: serde_json::Value = serde_json::from_str(doc).unwrap();
    claimed["jurisdiction"] = "JP".into();
    claimed["regulations"] = serde_json::json!([{"law": "jp_prtr", "subject": {"kind": "product"},
        "as_of": "2026-12-27", "status": "applicable", "conditions_verified": true,
        "rationale": "synthetic", "references": [{"source_id": "qa", "locator": "x"}]}]);
    assert_eq!(status(&["sds", "-", "--detailed"], &claimed.to_string()), 0);
    claimed["composition"]["components"] = serde_json::json!([]);
    assert_eq!(status(&["sds", "-", "--detailed"], &claimed.to_string()), 1);
    assert_eq!(status(&["sds", "-", "--detailed"], "{"), 2);
    assert_eq!(status(&["sds", "no-such-file", "--detailed"], ""), 2);
    assert_eq!(status(&["sds", "-", "--detailed", "--roundtrip"], doc), 2);
    assert_eq!(status(&["sds", "synthetic-sds.json", "--detailed"], ""), 3);
}

#[test]
fn legacy_behaviour_is_kept_without_detailed() {
    assert_eq!(status(&["sds", "synthetic-sds.json"], ""), 0);
    assert_eq!(status(&["sds", "-"], "{"), 2);
}

#[test]
fn regulatory_labels_are_added_beside_the_codes() {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_chemilva"))
        .args(["regulatory", "--law", "jp_ishl", "--cas", "71-43-2"])
        .args(["--as-of", "2026-12-27", "--lang", "zh-tw"])
        .output()
        .unwrap();
    assert!(out.status.success());
    let value: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(value["status"], "needs_review");
    assert_eq!(value["labels"]["status"], "需要複核");
    assert_eq!(value["labels"]["reasons"].as_array().unwrap().len(), 2);
}

#[test]
fn classify_matches_the_shared_golden_result() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/chemilva");
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_chemilva"))
        .arg("classify")
        .arg(root.join("inputs/synthetic-classify.json"))
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let actual: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let expected: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(root.join("classify-expected.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(actual, expected);
}

#[test]
fn classify_refuses_mole_percent() {
    use std::io::Write;
    let mut child = std::process::Command::new(env!("CARGO_BIN_EXE_chemilva"))
        .args(["classify", "-"])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let doc = r#"{"id":"m","complete":true,"components":[{"id":"a","basis":"mole_percent","concentration":{"min":"1","max":"1"}}]}"#;
    child
        .stdin
        .take()
        .unwrap()
        .write_all(doc.as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("mole percent"));
}

#[test]
fn transport_matches_the_shared_golden_result() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/chemilva");
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_chemilva"))
        .arg("transport")
        .arg(root.join("inputs/synthetic-transport.json"))
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let actual: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let expected: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(root.join("transport-expected.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(actual, expected);
}

#[test]
fn us49_matches_the_shared_golden_result() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/chemilva");
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_chemilva"))
        .args(["transport", "--rules", "us49"])
        .arg(root.join("inputs/synthetic-us49.json"))
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let actual: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let expected: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(root.join("us49-expected.json")).unwrap())
            .unwrap();
    assert_eq!(actual, expected);
}

#[test]
fn jp_ship_matches_the_shared_golden_result() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/chemilva");
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_chemilva"))
        .args(["transport", "--rules", "jp-ship"])
        .arg(root.join("inputs/synthetic-jp-ship.json"))
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let actual: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let expected: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(root.join("jp-ship-expected.json")).unwrap())
            .unwrap();
    assert_eq!(actual, expected);
}

#[test]
fn jp_air_matches_the_shared_golden_result() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/chemilva");
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_chemilva"))
        .args(["transport", "--rules", "jp-air"])
        .arg(root.join("inputs/synthetic-jp-air.json"))
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let actual: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let expected: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(root.join("jp-air-expected.json")).unwrap())
            .unwrap();
    assert_eq!(actual, expected);
}

#[test]
fn sds_us49_check_is_not_evaluated_without_section_14_data() {
    let out = run(&["sds", "--us49", "synthetic-sds.json"], "");
    assert_eq!(out.status.code(), Some(0));
    let report: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(report["status"], "not_evaluated");
}
