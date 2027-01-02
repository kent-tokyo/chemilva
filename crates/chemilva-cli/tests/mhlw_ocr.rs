//! Scans are read without any other program: `PATH` is empty in every test. Only
//! the ignored test downloads the OCR models.
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const MODELS: &str = "CHEMILVA_MOJIFOLIA_MODELS";

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

fn command(input: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_chemilva"));
    command
        .args(["mhlw", "extract-text", "--input", input.to_str().unwrap()])
        .env("PATH", "")
        .env(MODELS, "off");
    command
}

fn text(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr)
}

#[test]
fn a_scan_that_cannot_be_read_says_why() {
    for name in ["ocr_row.png", "ocr_row.pdf", "ocr_two_pages.tiff"] {
        for (setting, message) in [
            ("off", "turned off by CHEMILVA_MOJIFOLIA_MODELS=off"),
            ("missing/local-v6.toml", "missing/local-v6.toml"),
        ] {
            let out = command(&fixture(name))
                .env(MODELS, setting)
                .output()
                .unwrap();
            assert!(!out.status.success(), "{name}");
            assert!(text(&out).contains(message), "{name}: {}", text(&out));
        }
    }
}

#[test]
fn a_damaged_image_or_pdf_is_an_error() {
    let dir = tempfile::tempdir().unwrap();
    for (name, content) in [("a.png", "png"), ("a.tif", "II*"), ("a.pdf", "%PDF-1.4")] {
        let path = dir.path().join(name);
        std::fs::write(&path, content).unwrap();
        let out = command(&path).output().unwrap();
        assert!(!out.status.success(), "{name}");
        assert!(!text(&out).contains("turned off"), "{name}: {}", text(&out));
    }
}

/// Run with `--ignored`. Slow without optimisation.
#[test]
#[ignore = "downloads about 44 MB"]
fn without_any_setting_scans_are_read_and_the_models_kept() {
    let home = tempfile::tempdir().unwrap();
    for (name, pages, download) in [
        ("ocr_row.png", 1, true),
        ("ocr_row.pdf", 1, false),
        ("ocr_two_pages.tiff", 2, false),
    ] {
        let out = command(&fixture(name))
            .env_remove(MODELS)
            .env("HOME", home.path())
            .env("XDG_CACHE_HOME", home.path().join("cache"))
            .env("LOCALAPPDATA", home.path())
            .output()
            .unwrap();
        // The cells of one row end up on one line, left to right.
        let rows = text(&out).matches("108-88-3\t50-60").count();
        assert_eq!(rows, pages, "{name}: {}", text(&out));
        assert_eq!(text(&out).contains("downloading"), download, "{name}");
    }
}
