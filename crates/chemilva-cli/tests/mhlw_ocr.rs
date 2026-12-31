//! Scanned documents go to `pdftotext`, `pdftoppm` and `tesseract`. Shell
//! scripts stand in for them, so no such program is needed.
#![cfg(unix)]
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const SDS_JSON: &str =
    include_str!("fixtures/mhlw_golden/single_substance_ethanol.expected_official_sds.json");

/// A directory holding the given tools, used as the whole `PATH`.
struct Tools {
    dir: tempfile::TempDir,
}

impl Tools {
    fn new(scripts: &[(&str, &str)]) -> Self {
        let dir = tempfile::tempdir().unwrap();
        for (name, body) in scripts {
            let path = dir.path().join(name);
            fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        }
        Self { dir }
    }

    fn file(&self, name: &str, content: &[u8]) -> PathBuf {
        let path = self.dir.path().join(name);
        fs::write(&path, content).unwrap();
        path
    }

    fn extract(&self, input: &Path) -> Output {
        Command::new(env!("CARGO_BIN_EXE_chemilva"))
            .args(["mhlw", "extract-text", "--input", input.to_str().unwrap()])
            .env("PATH", self.dir.path())
            .output()
            .expect("run chemilva")
    }
}

fn text(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr)
}

/// `pdftoppm -r 300 -png <pdf> <prefix>` writing one page.
const ONE_PAGE: (&str, &str) = ("pdftoppm", r#": > "$5-1.png""#);
/// `tesseract <input> <stem> -l <langs>`.
const READS: (&str, &str) = ("tesseract", r#"echo "text read by OCR" > "$2.txt""#);

/// Not a PDF, so there is no text layer to read.
const SCAN: &[u8] = b"%PDF-1.4\nscanned";

#[test]
fn a_long_pdftotext_result_is_used_without_ocr() {
    let line = "printf '%0250d' 0";
    let tools = Tools::new(&[("pdftotext", line)]);
    let out = tools.extract(&tools.file("a.pdf", SCAN));
    assert!(out.status.success(), "{}", text(&out));
    assert!(text(&out).contains(&"0".repeat(250)), "{}", text(&out));
}

#[test]
fn a_scan_is_read_by_ocr_page_by_page() {
    for pdftotext in ["exit 1", "printf ' \\n'"] {
        let tools = Tools::new(&[("pdftotext", pdftotext), ONE_PAGE, READS]);
        let out = tools.extract(&tools.file("a.pdf", SCAN));
        assert!(text(&out).contains("text read by OCR"), "{}", text(&out));
    }
}

#[test]
fn ocr_falls_back_to_english_without_the_japanese_pack() {
    let only_english = (
        "tesseract",
        r#"[ "$4" = eng ] || exit 1; echo "english only" > "$2.txt""#,
    );
    let tools = Tools::new(&[ONE_PAGE, only_english]);
    let out = tools.extract(&tools.file("a.pdf", SCAN));
    assert!(text(&out).contains("english only"), "{}", text(&out));
    let out = tools.extract(&tools.file("a.png", b"png"));
    assert!(text(&out).contains("english only"), "{}", text(&out));
}

#[test]
fn a_scan_without_working_tools_says_what_is_missing() {
    let cases: [(&[(&str, &str)], &str); 3] = [
        (&[], "pdftoppm not found"),
        (&[("pdftoppm", "exit 2")], "pdftoppm exited with"),
        (&[("pdftoppm", "exit 0")], "pdftoppm produced no images"),
    ];
    for (scripts, message) in cases {
        let tools = Tools::new(scripts);
        let out = tools.extract(&tools.file("a.pdf", SCAN));
        assert!(!out.status.success());
        assert!(text(&out).contains(message), "{message}: {}", text(&out));
    }
}

#[test]
fn ocr_that_reads_nothing_leaves_the_text_empty() {
    // tesseract fails in both languages, so no page gives any text.
    let tools = Tools::new(&[ONE_PAGE, ("tesseract", "exit 1")]);
    let out = tools.extract(&tools.file("a.pdf", SCAN));
    assert!(out.status.success(), "{}", text(&out));
    assert!(String::from_utf8_lossy(&out.stdout).trim().is_empty());
}

#[test]
fn an_image_needs_tesseract() {
    for (scripts, message) in [
        (&[][..], "tesseract not found"),
        (&[("tesseract", "exit 3")][..], "tesseract exited with"),
    ] {
        let tools = Tools::new(scripts);
        let out = tools.extract(&tools.file("a.png", b"png"));
        assert!(!out.status.success());
        assert!(text(&out).contains(message), "{message}: {}", text(&out));
    }
}

#[test]
fn a_text_layer_is_kept_when_pdftotext_gives_much_less() {
    let tools = Tools::new(&[("pdftotext", "echo short")]);
    let json = tools.file("sds.json", SDS_JSON.as_bytes());
    let pdf = tools.dir.path().join("sds.pdf");
    let rendered = Command::new(env!("CARGO_BIN_EXE_chemilva"))
        .args(["mhlw", "render", "--input", json.to_str().unwrap()])
        .args(["--output", pdf.to_str().unwrap(), "--to", "pdf"])
        .output()
        .unwrap();
    assert!(rendered.status.success(), "{}", text(&rendered));
    let out = tools.extract(&pdf);
    assert!(out.status.success(), "{}", text(&out));
    let body = String::from_utf8_lossy(&out.stdout);
    assert!(body.contains("64-17-5"), "{body}");
    assert!(!body.starts_with("short"), "{body}");
}
