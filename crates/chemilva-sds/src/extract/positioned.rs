//! Lines rebuilt from words with positions, as an OCR engine or a PDF reader
//! reports them. The engine that read the page stays outside this crate.

use super::{Extraction, ExtractionStatus, Line, extract};
use chemilva_core::{Date, Error};
use serde::{Deserialize, Serialize};

/// Below this a word may be misread, so nothing read from it counts without a
/// person.
pub const MIN_CONFIDENCE: f64 = 0.8;

const MAX_WORDS: usize = 500_000;

/// A word or a text run. `box` is `[left, top, right, bottom]` with y growing
/// downwards, in any unit; `confidence` is between 0 and 1 and absent for text
/// that was not recognised from an image.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Word {
    pub text: String,
    pub r#box: [f64; 4],
    #[serde(default)]
    pub confidence: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Page {
    pub words: Vec<Word>,
}

/// Where a rebuilt line is on its page.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Position {
    /// From 1.
    pub page: usize,
    pub r#box: [f64; 4],
    /// The lowest confidence of its words, when any states one.
    pub confidence: Option<f64>,
}

fn middle(w: &Word) -> f64 {
    (w.r#box[1] + w.r#box[3]) / 2.0
}

fn height(w: &Word) -> f64 {
    w.r#box[3] - w.r#box[1]
}

fn cjk(c: char) -> bool {
    matches!(c, '\u{3000}'..='\u{30ff}' | '\u{3400}'..='\u{9fff}' | '\u{ac00}'..='\u{d7af}' | '\u{ff00}'..='\u{ffef}')
}

/// Words of one row joined left to right; a gap wider than the letters are
/// high starts a new cell.
fn join(row: &[&Word]) -> String {
    let mut text = String::new();
    let mut before: Option<&Word> = None;
    for w in row {
        if let Some(b) = before {
            if w.r#box[0] - b.r#box[2] > height(b).max(height(w)) {
                text.push('\t');
            } else if !(b.text.ends_with(cjk) && w.text.starts_with(cjk)) {
                text.push(' ');
            }
        }
        text.push_str(w.text.trim());
        before = Some(w);
    }
    text
}

/// Rows of words, top to bottom, with the position of each row.
pub fn lines_from_pages(pages: &[Page]) -> Result<(Vec<Line>, Vec<Position>), Error> {
    if pages.iter().map(|p| p.words.len()).sum::<usize>() > MAX_WORDS {
        return Err(Error(format!("more than {MAX_WORDS} words")));
    }
    let mut lines = Vec::new();
    let mut positions = Vec::new();
    for (page, body) in pages.iter().enumerate() {
        let mut words: Vec<&Word> = Vec::new();
        for w in &body.words {
            let [left, top, right, bottom] = w.r#box;
            if !(w.r#box.iter().all(|v| v.is_finite()) && left <= right && top <= bottom) {
                return Err(Error(format!("page {}: a box is not valid", page + 1)));
            }
            if w.confidence.is_some_and(|c| !(0.0..=1.0).contains(&c)) {
                return Err(Error(format!(
                    "page {}: confidence must be from 0 to 1",
                    page + 1
                )));
            }
            if !w.text.trim().is_empty() {
                words.push(w);
            }
        }
        words.sort_by(|a, b| middle(a).total_cmp(&middle(b)));
        let mut rows: Vec<Vec<&Word>> = Vec::new();
        for w in words {
            match rows.last_mut() {
                // Measured from the first word of the row, so that a slope
                // cannot chain one row into the next.
                Some(row) if middle(w) - middle(row[0]) < height(w).min(height(row[0])) / 2.0 => {
                    row.push(w)
                }
                _ => rows.push(vec![w]),
            }
        }
        for (n, mut row) in rows.into_iter().enumerate() {
            row.sort_by(|a, b| a.r#box[0].total_cmp(&b.r#box[0]));
            let mut around = row[0].r#box;
            let mut confidence: Option<f64> = None;
            for w in &row {
                around = [
                    around[0].min(w.r#box[0]),
                    around[1].min(w.r#box[1]),
                    around[2].max(w.r#box[2]),
                    around[3].max(w.r#box[3]),
                ];
                if let Some(c) = w.confidence {
                    confidence = Some(confidence.map_or(c, |m| m.min(c)));
                }
            }
            lines.push(Line {
                location: format!("p.{} l.{}", page + 1, n + 1),
                text: join(&row),
            });
            positions.push(Position {
                page: page + 1,
                r#box: around,
                confidence,
            });
        }
    }
    Ok((lines, positions))
}

/// [`extract`] from positioned words. A component read from a line below
/// [`MIN_CONFIDENCE`] carries `low_confidence` and stays out of the draft.
pub fn extract_pages(
    pages: &[Page],
    as_of: Option<&Date>,
) -> Result<(Extraction, Vec<Position>), Error> {
    let (lines, positions) = lines_from_pages(pages)?;
    let mut found = extract(&lines, as_of)?;
    for c in &mut found.components {
        let doubtful = c.sources.iter().any(|s| {
            positions[s.index]
                .confidence
                .is_some_and(|v| v < MIN_CONFIDENCE)
        });
        if doubtful {
            c.reasons.push("low_confidence");
            if found.status == ExtractionStatus::Complete {
                found.status = ExtractionStatus::NeedsReview;
            }
        }
    }
    Ok((found, positions))
}

/// Whether the text layer of a page is too thin or too garbled to read, so that
/// the page should be recognised from its image.
pub fn needs_ocr(page_text: &str) -> bool {
    let (mut seen, mut broken) = (0usize, 0usize);
    for c in page_text.chars().filter(|c| !c.is_whitespace()) {
        seen += 1;
        if c == '\u{fffd}' || c.is_control() || matches!(c, '\u{e000}'..='\u{f8ff}') {
            broken += 1;
        }
    }
    seen < 50 || broken * 10 > seen
}
