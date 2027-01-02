//! Scanned documents go to `pdftotext`, `pdftoppm` and `tesseract`. Shell scripts
//! stand in for them, so no such program is needed. mojifolia is built in; only
//! the ignored test downloads its models.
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
            .env("CHEMILVA_MOJIFOLIA_MODELS", "off");
        command
    }

    fn extract(&self, input: &Path) -> Output {
        self.command(input).output().expect("run chemilva")
    }

    /// With a manifest that is not there, so that mojifolia fails on every page.
    fn extract_without_models(&self, input: &Path) -> Output {
        self.command(input)
            .env("CHEMILVA_MOJIFOLIA_MODELS", "missing/local-v6.toml")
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
fn tesseract_reads_when_mojifolia_has_no_models() {
    let tools = Tools::new(&[ONE_PAGE, READS]);
    for input in [tools.file("a.pdf", SCAN), tools.file("a.png", b"png")] {
        let out = tools.extract_without_models(&input);
        assert!(text(&out).contains("text read by OCR"), "{}", text(&out));
        assert!(text(&out).contains("trying tesseract"), "{}", text(&out));
    }
}

#[test]
fn mojifolia_is_not_asked_when_off_or_for_tiff() {
    let tools = Tools::new(&[READS]);
    for out in [
        tools.extract(&tools.file("a.png", b"png")),
        tools.extract_without_models(&tools.file("a.TIFF", b"tiff")),
    ] {
        assert!(text(&out).contains("text read by OCR"), "{}", text(&out));
        assert!(!text(&out).contains("mojifolia"), "{}", text(&out));
    }
}

#[test]
fn an_image_that_neither_engine_reads_names_both_problems() {
    let tools = Tools::new(&[]);
    let out = tools.extract_without_models(&tools.file("a.png", b"png"));
    assert!(!out.status.success());
    for message in ["missing/local-v6.toml", "tesseract not found"] {
        assert!(text(&out).contains(message), "{message}: {}", text(&out));
    }
}

/// Run with `--ignored`. Slow without optimisation.
#[test]
#[ignore = "downloads about 44 MB"]
fn without_any_setting_mojifolia_reads_an_image_and_keeps_its_models() {
    let tools = Tools::new(&[]);
    let image = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/ocr_row.png");
    for download in [true, false] {
        let out = tools
            .command(&image)
            .env_remove("CHEMILVA_MOJIFOLIA_MODELS")
            .env("HOME", tools.dir.path())
            .env("XDG_CACHE_HOME", tools.dir.path().join("cache"))
            .env("LOCALAPPDATA", tools.dir.path())
            .output()
            .unwrap();
        // The cells of one row end up on one line, left to right.
        assert!(text(&out).contains("108-88-3\t50-60"), "{}", text(&out));
        assert_eq!(
            text(&out).contains("downloading"),
            download,
            "{}",
            text(&out)
        );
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
