//! OCR of page images with the built-in mojifolia engine, and with the
//! `tesseract` command for what it cannot read.

use std::cell::OnceCell;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;

use chemilva_sds::{lines_from_pages, Word};
use mojifolia::{Engine, Options, PageStatus};

use super::read_decoded;
use crate::error::SdsError;

mod models;

/// Environment variable with the path of a mojifolia model manifest to use in
/// place of the downloaded models, or `off` to use only tesseract.
const MODELS: &str = "CHEMILVA_MOJIFOLIA_MODELS";

/// Reads page images. The models are loaded for the first page and kept for the
/// others. A page that mojifolia cannot read goes to tesseract.
#[derive(Default)]
pub(super) struct Ocr {
    engine: OnceCell<Result<Engine, String>>,
}

impl Ocr {
    pub(super) fn read(&self, image: &Path) -> Result<String, SdsError> {
        // An absolute path cannot be mistaken for an option.
        let image = std::path::absolute(image).map_err(|e| SdsError::Extract(e.to_string()))?;
        let setting = std::env::var_os(MODELS).filter(|v| !v.is_empty());
        // mojifolia does not decode TIFF.
        let tiff = image
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("tif") || e.eq_ignore_ascii_case("tiff"));
        if tiff || setting.as_ref().is_some_and(|v| v == "off") {
            return tesseract(&image);
        }
        // A panic in the engine must not cost the page.
        let read = catch_unwind(AssertUnwindSafe(|| {
            let engine = self
                .engine
                .get_or_init(|| load(setting.as_ref().map(Path::new)))
                .as_ref()
                .map_err(Clone::clone)?;
            mojifolia(engine, &image)
        }));
        read.unwrap_or_else(|_| Err("the engine panicked".into()))
            .or_else(|first| {
                tracing::warn!("mojifolia: {first}; trying tesseract");
                tesseract(&image).map_err(|second| {
                    let second = match second {
                        SdsError::Extract(message) => message,
                        other => other.to_string(),
                    };
                    SdsError::Extract(format!("mojifolia: {first}; {second}"))
                })
            })
    }
}

fn load(manifest: Option<&Path>) -> Result<Engine, String> {
    let manifest = match manifest {
        Some(path) => path.to_path_buf(),
        None => models::manifest()?,
    };
    Engine::from_manifest(&manifest).map_err(|e| format!("{}: {e}", manifest.display()))
}

fn mojifolia(engine: &Engine, image: &Path) -> Result<String, String> {
    let bytes = std::fs::read(image).map_err(|e| e.to_string())?;
    let page = engine
        .recognize_bytes(&bytes, &Options::default())
        .map_err(|e| e.to_string())?;
    if page.status == PageStatus::Failed {
        return Err("no line was read".into());
    }
    rows(page)
}

/// Boxes that stand side by side, such as the cells of a table row, as one line.
fn rows(page: mojifolia::Page) -> Result<String, String> {
    let words = page
        .lines
        .into_iter()
        .map(|line| {
            let (left, top, right, bottom) = line.quad.bounds();
            Word {
                text: line.text,
                r#box: [left, top, right, bottom],
                confidence: None,
            }
        })
        .collect();
    let (lines, _) =
        lines_from_pages(&[chemilva_sds::Page { words }]).map_err(|e| e.to_string())?;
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

#[cfg(test)]
mod tests {
    use super::*;
    use mojifolia::{Direction, Language, Line, LineStatus, Page, Quad, Role};

    fn line(text: &str, left: f64, top: f64) -> Line {
        Line {
            id: text.into(),
            quad: Quad::from_rect(left, top, 80.0, 20.0),
            direction: Direction::Horizontal,
            reading_order: 0,
            role: Role::Body,
            parent: None,
            text: text.into(),
            language: Language::Ja,
            status: LineStatus::Recognized,
            score: None,
            chars: vec![],
            candidates: vec![],
            flags: vec![],
        }
    }

    #[test]
    fn cells_of_one_row_are_one_line_from_left_to_right() {
        let page = Page {
            schema_version: String::new(),
            page_number: 1,
            width: 400,
            height: 100,
            status: PageStatus::Ok,
            models: vec![],
            warnings: vec![],
            transforms: vec![],
            lines: vec![
                line("99.5", 300.0, 52.0),
                line("64-17-5", 10.0, 50.0),
                line("組成", 10.0, 10.0),
            ],
            tables: vec![],
        };
        assert_eq!(rows(page).unwrap(), "組成\n64-17-5\t99.5\n");
    }
}
