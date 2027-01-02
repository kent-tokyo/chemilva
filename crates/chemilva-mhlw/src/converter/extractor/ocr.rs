//! OCR of page images with the built-in mojifolia engine.

use std::io::Cursor;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};

use chemilva_sds::{lines_from_pages, Page, Word};
use mojifolia::{Engine, Options, PageStatus};

use crate::error::SdsError;

mod models;
pub use models::{fetch_ocr_models, ocr_model_files, OcrModelFile, OcrModelState};

/// Environment variable with the path of a mojifolia model manifest to use in
/// place of the downloaded models, or `off` for no OCR and no download.
const MODELS: &str = "CHEMILVA_MOJIFOLIA_MODELS";

/// Reads page images with models that are loaded once.
pub(super) struct Ocr(Engine);

impl Ocr {
    /// Downloads the models when they are needed and not there yet.
    pub(super) fn new() -> Result<Self, SdsError> {
        guarded(load).map(Self)
    }

    /// Text of one page of 8-bit RGB pixels. Blank when no line was found.
    pub(super) fn read_rgb(&self, width: u32, height: u32, rgb: &[u8]) -> Result<String, SdsError> {
        text_of(self.words_rgb(width, height, rgb)?)
    }

    /// The lines of one page with their places and how sure the engine is of
    /// each. Empty when no line was found.
    pub(super) fn words_rgb(
        &self,
        width: u32,
        height: u32,
        rgb: &[u8],
    ) -> Result<Vec<Word>, SdsError> {
        guarded(|| {
            let page = self
                .0
                .recognize_rgb(width, height, rgb, &Options::default());
            Ok(words(page.map_err(|e| e.to_string())?))
        })
    }
}

/// A panic in the engine must not end the program.
fn guarded<T>(work: impl FnOnce() -> Result<T, String>) -> Result<T, SdsError> {
    catch_unwind(AssertUnwindSafe(work))
        .unwrap_or_else(|_| Err("the engine panicked".into()))
        .map_err(|e| SdsError::Extract(format!("OCR: {e}")))
}

/// [`Ocr::words_rgb`] for each page of an image file.
pub(super) fn image_words(path: &Path) -> Result<Vec<Page>, SdsError> {
    let bytes = super::read_bytes(path)?;
    let pages = decode(bytes).map_err(|e| SdsError::Extract(format!("image: {e}")))?;
    let ocr = Ocr::new()?;
    pages
        .into_iter()
        .map(|page| {
            let words = ocr.words_rgb(page.width(), page.height(), &page)?;
            Ok(Page { words })
        })
        .collect()
}

/// Text of an image file (PNG, JPEG or TIFF, each page of it).
pub(super) fn read_image(path: &Path) -> Result<String, SdsError> {
    let bytes = super::read_bytes(path)?;
    let pages = decode(bytes).map_err(|e| SdsError::Extract(format!("image: {e}")))?;
    let ocr = Ocr::new()?;
    let mut out = String::new();
    for page in pages {
        out.push_str(&ocr.read_rgb(page.width(), page.height(), &page)?);
    }
    if out.is_empty() {
        return Err(SdsError::Extract("OCR: no line was read".into()));
    }
    Ok(out)
}

fn decode(mut bytes: Vec<u8>) -> image::ImageResult<Vec<image::RgbImage>> {
    let format = image::guess_format(&bytes)?;
    if format != image::ImageFormat::Tiff {
        return Ok(vec![
            image::load_from_memory_with_format(&bytes, format)?.to_rgb8()
        ]);
    }
    let directories = tiff_directories(&bytes);
    if directories.is_empty() {
        return Ok(vec![
            image::load_from_memory_with_format(&bytes, format)?.to_rgb8()
        ]);
    }
    directories
        .into_iter()
        .map(|directory| {
            // `image` reads the first page only, so make each page the first.
            bytes[4..8].copy_from_slice(&directory);
            let page = image::load(Cursor::new(&bytes), format)?;
            Ok(page.to_rgb8())
        })
        .collect()
}

/// The offset of each page of a TIFF file, as it is written in the file. Empty
/// for a BigTIFF or damaged file.
fn tiff_directories(bytes: &[u8]) -> Vec<[u8; 4]> {
    let little = match bytes.get(..4) {
        Some([b'I', b'I', 42, 0]) => true,
        Some([b'M', b'M', 0, 42]) => false,
        _ => return Vec::new(),
    };
    let number = |b: [u8; 4]| {
        if little {
            u32::from_le_bytes(b)
        } else {
            u32::from_be_bytes(b)
        }
    };
    let at = |offset: usize| bytes.get(offset..)?.first_chunk::<4>().copied();
    let mut found: Vec<[u8; 4]> = Vec::new();
    let mut next = at(4);
    while let Some(offset) = next.filter(|o| number(*o) != 0 && !found.contains(o)) {
        let start = number(offset) as usize;
        let Some(count) = bytes.get(start..).and_then(|b| b.first_chunk::<2>()) else {
            break;
        };
        let count = if little {
            u16::from_le_bytes(*count)
        } else {
            u16::from_be_bytes(*count)
        };
        found.push(offset);
        next = at(start + 2 + usize::from(count) * 12);
    }
    found
}

fn load() -> Result<Engine, String> {
    let manifest = match std::env::var_os(MODELS).filter(|v| !v.is_empty()) {
        Some(v) if v == "off" => return Err(format!("turned off by {MODELS}=off")),
        Some(path) => PathBuf::from(path),
        None => models::manifest()?,
    };
    Engine::from_manifest(&manifest).map_err(|e| format!("{}: {e}", manifest.display()))
}

/// Each recognised line as a word at its place.
fn words(page: mojifolia::Page) -> Vec<Word> {
    if page.status == PageStatus::Failed {
        return Vec::new();
    }
    page.lines
        .into_iter()
        .map(|line| {
            let (left, top, right, bottom) = line.quad.bounds();
            Word {
                confidence: line.score.map(|s| f64::from(s.value).clamp(0.0, 1.0)),
                text: line.text,
                r#box: [left, top, right, bottom],
            }
        })
        .collect()
}

/// Boxes that stand side by side, such as the cells of a table row, as one line.
fn text_of(words: Vec<Word>) -> Result<String, SdsError> {
    let (lines, _) =
        lines_from_pages(&[Page { words }]).map_err(|e| SdsError::Extract(e.to_string()))?;
    Ok(lines.into_iter().map(|line| line.text + "\n").collect())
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

    /// Pages of one grey value each.
    fn tiff(greys: &[u8]) -> Vec<u8> {
        let mut file = Cursor::new(Vec::new());
        let mut encoder = tiff::encoder::TiffEncoder::new(&mut file).unwrap();
        for grey in greys {
            encoder
                .write_image::<tiff::encoder::colortype::Gray8>(2, 1, &[*grey; 2])
                .unwrap();
        }
        file.into_inner()
    }

    #[test]
    fn every_page_of_a_tiff_is_decoded_in_order() {
        let pages = decode(tiff(&[10, 20, 30])).unwrap();
        let greys: Vec<_> = pages.iter().map(|p| p.get_pixel(1, 0).0).collect();
        assert_eq!(greys, [[10; 3], [20; 3], [30; 3]]);
    }

    #[test]
    fn damaged_tiff_directories_end_the_list() {
        // Big-endian: one directory without entries that points back to itself.
        let looped = [b'M', b'M', 0, 42, 0, 0, 0, 8, 0, 0, 0, 0, 0, 8];
        assert_eq!(tiff_directories(&looped), [[0, 0, 0, 8]]);
        assert!(tiff_directories(b"II*\0\xff\xff\xff\xff").is_empty());
        assert!(tiff_directories(b"II").is_empty());
        assert!(decode(b"II*\0\xff\xff\xff\xff".to_vec()).is_err());
        assert!(decode(b"not an image".to_vec()).is_err());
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
        assert_eq!(text_of(words(page)).unwrap(), "組成\n64-17-5\t99.5\n");
    }
}
