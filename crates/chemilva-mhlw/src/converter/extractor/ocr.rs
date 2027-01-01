//! OCR of page images with the `mojifolia` command when its models are
//! configured, and with `tesseract` otherwise.

use std::path::{Path, PathBuf};
use std::process::Command;

use chemilva_sds::{lines_from_pages, Page, Word};
use serde::Deserialize;

use super::read_decoded;
use crate::error::SdsError;

/// Environment variable with the path of a mojifolia model manifest
/// (`local-v6.toml`). OCR uses mojifolia only when it is set.
const MODELS: &str = "CHEMILVA_MOJIFOLIA_MODELS";

/// Reads page images. mojifolia is optional, and a page it cannot read goes to
/// tesseract.
pub(super) struct Ocr {
    models: Option<PathBuf>,
}

impl Ocr {
    pub(super) fn from_env() -> Self {
        Self {
            models: std::env::var_os(MODELS)
                .filter(|v| !v.is_empty())
                .map(PathBuf::from),
        }
    }

    pub(super) fn read(&self, image: &Path) -> Result<String, SdsError> {
        // An absolute path cannot be mistaken for an option.
        let image = std::path::absolute(image).map_err(|e| SdsError::Extract(e.to_string()))?;
        let Some(models) = &self.models else {
            return tesseract(&image);
        };
        mojifolia(&image, models).or_else(|first| {
            tracing::warn!("{first}; trying tesseract");
            tesseract(&image).map_err(|second| {
                SdsError::Extract(format!("{}; {}", detail(first), detail(second)))
            })
        })
    }
}

fn detail(error: SdsError) -> String {
    match error {
        SdsError::Extract(message) => message,
        other => other.to_string(),
    }
}

/// The parts used of `mojifolia recognize --format json`.
#[derive(Deserialize)]
struct Recognized {
    status: String,
    lines: Vec<RecognizedLine>,
}

#[derive(Deserialize)]
struct RecognizedLine {
    text: String,
    quad: Vec<Point>,
}

#[derive(Deserialize)]
struct Point {
    x: f64,
    y: f64,
}

fn mojifolia(image: &Path, models: &Path) -> Result<String, SdsError> {
    let out = Command::new("mojifolia")
        .arg("recognize")
        .arg(image)
        .arg("--models")
        .arg(models)
        .args(["--lang", "auto", "--format", "json"])
        .output()
        .map_err(|e| {
            SdsError::Extract(format!(
                "mojifolia not found ({e}). Install: `cargo install mojifolia`"
            ))
        })?;
    if !out.status.success() {
        return Err(SdsError::Extract(format!(
            "mojifolia exited with {}: {}",
            out.status,
            String::from_utf8_lossy(&out.stderr).trim()
        )));
    }
    let page: Recognized = serde_json::from_slice(&out.stdout)
        .map_err(|e| SdsError::Extract(format!("mojifolia output not understood: {e}")))?;
    if page.status == "failed" {
        return Err(SdsError::Extract("mojifolia read no line".into()));
    }
    rows(page.lines)
}

/// Boxes that stand side by side, such as the cells of a table row, as one line.
fn rows(lines: Vec<RecognizedLine>) -> Result<String, SdsError> {
    let words = lines
        .into_iter()
        .filter(|line| !line.quad.is_empty())
        .map(|line| {
            let start = [
                f64::INFINITY,
                f64::INFINITY,
                f64::NEG_INFINITY,
                f64::NEG_INFINITY,
            ];
            let r#box = line.quad.iter().fold(start, |[l, t, r, b], p| {
                [l.min(p.x), t.min(p.y), r.max(p.x), b.max(p.y)]
            });
            Word {
                text: line.text,
                r#box,
                confidence: None,
            }
        })
        .collect();
    let (lines, _) = lines_from_pages(&[Page { words }])
        .map_err(|e| SdsError::Extract(format!("mojifolia output: {e}")))?;
    Ok(lines.into_iter().map(|line| line.text + "\n").collect())
}

/// Japanese and English first, then English when the Japanese data is missing.
fn tesseract(image: &Path) -> Result<String, SdsError> {
    let tmp = tempfile::tempdir().map_err(|e| SdsError::Extract(format!("OCR tmpdir: {e}")))?;
    let stem = tmp.path().join("ocr");
    try_tesseract(image, &stem, "jpn+eng").or_else(|_| try_tesseract(image, &stem, "eng"))?;
    read_decoded(&stem.with_extension("txt"))
}

fn try_tesseract(input: &Path, output_stem: &Path, lang: &str) -> Result<(), SdsError> {
    let status = std::process::Command::new("tesseract")
        .arg(input.to_str().unwrap_or(""))
        .arg(output_stem.to_str().unwrap_or(""))
        .args(["-l", lang])
        .status()
        .map_err(|e| {
            SdsError::Extract(format!(
                "tesseract not found ({e}). \
             Install: `brew install tesseract tesseract-lang` / \
             `apt install tesseract-ocr tesseract-ocr-jpn` / \
             https://github.com/UB-Mannheim/tesseract/wiki"
            ))
        })?;

    if !status.success() {
        return Err(SdsError::Extract(format!(
            "tesseract exited with {status} (lang={lang}; \
             ensure the language pack is installed)"
        )));
    }
    Ok(())
}
