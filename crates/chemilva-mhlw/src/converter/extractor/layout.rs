//! Lines of a PDF page rebuilt from where each glyph stands, so that the
//! columns of a table stay apart.

use std::collections::HashSet;

use chemilva_sds::{lines_from_pages, Page, Word};
use harumi::{Document, TextChar};

/// Glyphs whose baselines are closer than this (in em) are on one line.
const SAME_LINE_EM: f32 = 0.5;
/// A gap wider than this (in em) starts a new word.
const WORD_GAP_EM: f32 = 0.15;
/// The same glyph again within this (in em) is an overprint, not a letter.
const OVERPRINT_EM: f32 = 0.12;
/// A gap wider than this (in em) separates two cells.
const CELL_GAP_EM: f32 = 1.0;

/// Text of one page with a tab between cells, or `None` when the page cannot be
/// read this way (see [`page_words`]).
pub(super) fn page_text(document: &Document, page: u32, ordered: &str) -> Option<String> {
    let (lines, _) = lines_from_pages(&[Page {
        words: page_words(document, page, ordered)?,
    }])
    .ok()?;
    Some(lines.into_iter().map(|l| l.text + "\n").collect())
}

/// The words of one page with their places, or `None` when they cannot be told
/// from its glyphs: rotated or vertical text, or text that glyphs do not carry,
/// such as form fields.
pub(super) fn page_words(document: &Document, page: u32, ordered: &str) -> Option<Vec<Word>> {
    let (width, height) = document.page_size(page).ok()?;
    let chars = document.extract_text_chars(page).ok()?;
    let mut seen = HashSet::new();
    let mut glyphs: Vec<&TextChar> = Vec::new();
    for c in &chars {
        let size = c.font_size.abs().max(1.0);
        let [x, y] = c.origin;
        if c.text.trim().is_empty()
            || x < -size
            // Along a line, fonts with missing widths run past the edge.
            || x > 2.0 * width
            // The same limits as the reading-order text has.
            || y < -2.0 * size
            || y > height + size
        {
            continue;
        }
        // Fake bold draws the same glyph twice in one place.
        if !seen.insert((
            c.text.as_str(),
            (x * 2.0).round() as i32,
            (y * 2.0).round() as i32,
        )) {
            continue;
        }
        let turned = c.rotation_degrees.rem_euclid(360.0);
        if c.vertical || turned.min(360.0 - turned) > 1.0 {
            return None;
        }
        glyphs.push(c);
    }
    let read: usize = glyphs.iter().map(|c| c.text.chars().count()).sum();
    let all = ordered.chars().filter(|c| !c.is_whitespace()).count();
    if read * 10 < all * 9 {
        return None;
    }
    Some(words(glyphs))
}

/// Words with y growing downwards. All words of a line get the same box height,
/// so that `lines_from_pages` keeps the line together.
fn words(mut glyphs: Vec<&TextChar>) -> Vec<Word> {
    glyphs.sort_by(|a, b| b.origin[1].total_cmp(&a.origin[1]));
    let mut lines: Vec<Vec<&TextChar>> = Vec::new();
    for c in glyphs {
        match lines.last_mut() {
            Some(line)
                if line[0].origin[1] - c.origin[1]
                    < SAME_LINE_EM * line[0].font_size.max(c.font_size) =>
            {
                line.push(c)
            }
            _ => lines.push(vec![c]),
        }
    }
    let mut words = Vec::new();
    for mut line in lines {
        line.sort_by(|a, b| a.origin[0].total_cmp(&b.origin[0]));
        let size = line
            .iter()
            .map(|c| c.font_size.abs())
            .fold(1.0_f32, f32::max);
        let baseline = line[0].origin[1];
        let top = f64::from(-baseline - size * CELL_GAP_EM);
        let bottom = f64::from(-baseline);
        let mut open: Option<Word> = None;
        let mut before: Option<&TextChar> = None;
        for c in line {
            // Fake bold draws a glyph again, barely moved.
            if before.is_some_and(|b| {
                b.text == c.text && c.origin[0] - b.origin[0] < size * OVERPRINT_EM
            }) {
                continue;
            }
            before = Some(c);
            let [x, _, w, _] = c.bbox;
            let (left, right) = (f64::from(x), f64::from(x + w.max(0.0)));
            match &mut open {
                Some(word) if left - word.r#box[2] <= f64::from(size * WORD_GAP_EM) => {
                    word.text.push_str(&c.text);
                    word.r#box[2] = word.r#box[2].max(right);
                }
                _ => words.extend(open.replace(Word {
                    text: c.text.clone(),
                    r#box: [left, top, right.max(left), bottom],
                    confidence: None,
                })),
            }
        }
        words.extend(open);
    }
    words
}
