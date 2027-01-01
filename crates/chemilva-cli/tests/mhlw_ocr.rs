//! Scanned documents go to `pdftotext`, `pdftoppm`, `mojifolia` and `tesseract`.
//! Shell scripts stand in for them, so no such program is needed.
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

    fn command(&self, input: &Path) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_chemilva"));
        command
            .args(["mhlw", "extract-text", "--input", input.to_str().unwrap()])
            .env("PATH", self.dir.path())
            .env_remove("CHEMILVA_MOJIFOLIA_MODELS");
        command
    }

    fn extract(&self, input: &Path) -> Output {
        self.command(input).output().expect("run chemilva")
    }

    fn extract_with_mojifolia(&self, input: &Path) -> Output {
        self.command(input)
            .env("CHEMILVA_MOJIFOLIA_MODELS", "models/local-v6.toml")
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

/// `mojifolia recognize <image> --models <manifest> ...`: a table row of two
/// boxes, listed right to left, under a heading.
const MOJIFOLIA: (&str, &str) = (
    "mojifolia",
    r#"[ "$1 $3 $4" = "recognize --models models/local-v6.toml" ] || exit 2
echo '{"status": "ok", "lines": [
{"text": "99.5", "quad": [{"x":300,"y":52},{"x":340,"y":52},{"x":340,"y":70},{"x":300,"y":70}]},
{"text": "64-17-5", "quad": [{"x":10,"y":50},{"x":90,"y":50},{"x":90,"y":70},{"x":10,"y":70}]},
{"text": "組成", "quad": [{"x":10,"y":10},{"x":50,"y":10},{"x":50,"y":30},{"x":10,"y":30}]}]}'"#,
);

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
fn mojifolia_is_preferred_when_its_models_are_set() {
    let tools = Tools::new(&[ONE_PAGE, MOJIFOLIA, READS]);
    for input in [tools.file("a.pdf", SCAN), tools.file("a.png", b"png")] {
        let out = tools.extract_with_mojifolia(&input);
        let body = String::from_utf8_lossy(&out.stdout);
        // The cells of one row end up on one line, left to right.
        assert!(body.contains("組成\n64-17-5\t99.5\n"), "{}", text(&out));
        assert!(!body.contains("text read by OCR"), "{body}");

        let out = tools.extract(&input);
        assert!(text(&out).contains("text read by OCR"), "{}", text(&out));
    }
}

#[test]
fn tesseract_reads_what_mojifolia_cannot() {
    let broken = [
        None,
        Some("exit 4"),
        Some("echo not json"),
        Some(r#"echo '{"status": "failed", "lines": []}'"#),
    ];
    for body in broken {
        let mut scripts = vec![ONE_PAGE, READS];
        scripts.extend(body.map(|b| ("mojifolia", b)));
        let tools = Tools::new(&scripts);
        let out = tools.extract_with_mojifolia(&tools.file("a.pdf", SCAN));
        assert!(
            text(&out).contains("text read by OCR"),
            "{body:?}: {}",
            text(&out)
        );
    }
}

#[test]
fn an_image_that_neither_engine_reads_names_both_problems() {
    let tools = Tools::new(&[("mojifolia", "echo no manifest >&2; exit 4")]);
    let out = tools.extract_with_mojifolia(&tools.file("a.png", b"png"));
    assert!(!out.status.success());
    for message in ["no manifest", "tesseract not found"] {
        assert!(text(&out).contains(message), "{message}: {}", text(&out));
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
