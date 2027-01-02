//! PDF text from the text layer, and by OCR for scans.

use std::path::Path;

use chemilva_sds::{Page, Word};

use super::ocr::Ocr;
use crate::error::SdsError;

/// Character count below which we assume a PDF is image-only and attempt OCR.
const OCR_FALLBACK_THRESHOLD: usize = 200;

/// Resolution of the page images for OCR.
const OCR_DPI: f32 = 300.0;

/// Longest side of a page image in pixels; larger sheets get a lower resolution.
const OCR_MAX_SIDE: f32 = 6000.0;

/// Text of every page, line by line with a tab between table cells. A page that
/// cannot be read that way is given in reading order. Blank when the PDF has no
/// text layer.
fn pdf_text(path: &Path) -> harumi::Result<String> {
    let document = harumi::Document::from_file(path)?;
    let mut out = String::new();
    for page in 1..=document.page_count() {
        let ordered = document.extract_text_ordered(page)?;
        match super::layout::page_text(&document, page, &ordered) {
            Some(laid_out) => out.push_str(&laid_out),
            None => out.push_str(&ordered),
        }
        out.push('\n');
    }
    Ok(out)
}

/// Text layer first, then OCR.
pub(super) async fn extract_pdf_text(path: &Path) -> Result<String, SdsError> {
    let path = path.to_path_buf();
    tokio::task::spawn_blocking(move || {
        // harumi can panic on unsupported font encodings. The scan may still be
        // readable, so this is not an error yet.
        let text = std::panic::catch_unwind(|| pdf_text(&path))
            .unwrap_or_else(|_| {
                tracing::debug!("harumi panicked; will try OCR");
                Ok(String::new())
            })
            .unwrap_or_else(|e| {
                tracing::debug!("harumi error: {e}; will try OCR");
                String::new()
            });
        if text.trim().chars().count() >= OCR_FALLBACK_THRESHOLD {
            return Ok(text);
        }
        match ocr_pdf(&path) {
            Ok(read) if !read.trim().is_empty() => Ok(read),
            // OCR ran but found nothing; keep the short text.
            Ok(_) => Ok(text),
            // Signals that vision OCR may help.
            Err(e) => Err(SdsError::ImageOnlyPdf(e.to_string())),
        }
    })
    .await
    .unwrap_or_else(|e| Err(SdsError::Extract(e.to_string())))
}

/// The words of every page with their places: from the text layer, or from OCR
/// when the PDF has none to speak of.
pub(super) fn pdf_words(path: &Path) -> Result<Vec<Page>, SdsError> {
    let path = path.to_path_buf();
    let text = std::panic::catch_unwind(|| pdf_text(&path))
        .unwrap_or_else(|_| Ok(String::new()))
        .unwrap_or_default();
    let document =
        harumi::Document::from_file(&path).map_err(|e| SdsError::Extract(format!("PDF: {e}")))?;
    if text.trim().chars().count() >= OCR_FALLBACK_THRESHOLD {
        return (1..=document.page_count())
            .map(|page| text_words(&document, page))
            .collect();
    }
    let ocr = Ocr::new()?;
    (1..=document.page_count())
        .map(|page| {
            let (width, height, rgb) = page_image(&document, page)?;
            Ok(Page {
                words: ocr.words_rgb(width, height, &rgb)?,
            })
        })
        .collect()
}

/// A page of the text layer. Where glyphs do not give the places, each line in
/// reading order stands on its own.
fn text_words(document: &harumi::Document, page: u32) -> Result<Page, SdsError> {
    let ordered = document
        .extract_text_ordered(page)
        .map_err(|e| SdsError::Extract(format!("PDF: {e}")))?;
    let words = super::layout::page_words(document, page, &ordered).unwrap_or_else(|| {
        ordered
            .lines()
            .enumerate()
            .map(|(n, line)| {
                let top = (n * 2) as f64;
                Word {
                    text: line.into(),
                    r#box: [0.0, top, 1.0, top + 1.0],
                    confidence: None,
                }
            })
            .collect()
    });
    Ok(Page { words })
}

/// OCR of every page. An error when no page could be processed at all.
fn ocr_pdf(path: &Path) -> Result<String, SdsError> {
    let document =
        harumi::Document::from_file(path).map_err(|e| SdsError::Extract(format!("PDF: {e}")))?;
    let ocr = Ocr::new()?;
    let mut out = String::new();
    let mut failure = None;
    let mut processed = false;
    for page in 1..=document.page_count() {
        match ocr_page(&document, page, &ocr) {
            Ok(text) => {
                processed = true;
                out.push_str(&text);
                out.push('\n');
            }
            Err(e) => {
                tracing::warn!("page {page}: {e}");
                failure = failure.or(Some(e));
            }
        }
    }
    match failure {
        Some(e) if !processed => Err(e),
        _ => Ok(out),
    }
}

fn ocr_page(document: &harumi::Document, page: u32, ocr: &Ocr) -> Result<String, SdsError> {
    let (width, height, rgb) = page_image(document, page)?;
    ocr.read_rgb(width, height, &rgb)
}

/// A page as 8-bit RGB pixels for OCR.
fn page_image(document: &harumi::Document, page: u32) -> Result<(u32, u32, Vec<u8>), SdsError> {
    let error = |e: harumi::Error| SdsError::Extract(format!("cannot render: {e}"));
    let points = harumi::RenderOptions::new();
    let (width, height) = document.render_size(page, &points).map_err(error)?;
    let scale = (OCR_DPI / 72.0).min(OCR_MAX_SIDE / width.max(height) as f32);
    let image = document
        .render_page(page, &points.with_scale(scale))
        .map_err(error)?;
    for warning in &image.warnings {
        tracing::warn!("page {page}: {warning:?}");
    }
    // The background is opaque white, so alpha carries nothing.
    let rgb: Vec<u8> = image
        .data
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|pixel| [pixel[0], pixel[1], pixel[2]])
        .collect();
    Ok((image.width, image.height, rgb))
}
