use std::collections::{HashMap, HashSet};
use std::path::Path;

use crate::error::SdsError;

mod html;
mod layout;
mod ocr;
mod pdf;
mod web;

pub use chemilva_sds::{Page, Word};
pub use html::extract_text_from_html_str;
pub use ocr::{fetch_ocr_models, ocr_model_files, OcrModelFile, OcrModelState};
use pdf::{extract_pdf_text, pdf_words};
pub use web::{extract_text_from_url, extract_text_from_url_limited};

/// Default maximum characters to send to the LLM — consistent with ConvertConfig::default().
const DEFAULT_MAX_LLM_CHARS: usize = 80_000;

const MAX_BINARY_INPUT_BYTES: u64 = 500 * 1024 * 1024; // 500 MB for binary formats

const MAX_TEXT_INPUT_BYTES: u64 = 100 * 1024 * 1024; // 100 MB for text formats

#[non_exhaustive]
pub enum InputFormat {
    Pdf,
    Docx,
    Txt,
    Xlsx,
    Html,
    Url,
    Csv,
    Tsv,
    Markdown,
    Rtf,
    Odt,
    Pptx,
    /// Scanned pages, read by OCR.
    Image,
}

/// File extensions that [`extract_text`] accepts.
pub const SUPPORTED_EXTENSIONS: &[&str] = &[
    "pdf", "docx", "docm", "xlsx", "xls", "xlsm", "xlsb", "ods", "csv", "tsv", "txt", "md",
    "markdown", "html", "htm", "rtf", "odt", "pptx", "png", "jpg", "jpeg", "tif", "tiff",
];

pub fn detect_format(path: &Path) -> Result<InputFormat, SdsError> {
    detect_format_str(
        path.to_str()
            .ok_or_else(|| SdsError::UnsupportedFormat("(invalid path)".to_string()))?,
    )
}

/// Detect input format from a file path or URL string.
pub fn detect_format_str(input: &str) -> Result<InputFormat, SdsError> {
    if input.starts_with("http://") || input.starts_with("https://") {
        return Ok(InputFormat::Url);
    }
    let ext = std::path::Path::new(input)
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase());
    match ext.as_deref() {
        Some("pdf") => Ok(InputFormat::Pdf),
        Some("docx" | "docm") => Ok(InputFormat::Docx),
        Some("txt") => Ok(InputFormat::Txt),
        Some("xlsx" | "xls" | "xlsm" | "xlsb" | "ods") => Ok(InputFormat::Xlsx),
        Some("html" | "htm") => Ok(InputFormat::Html),
        Some("csv") => Ok(InputFormat::Csv),
        Some("tsv") => Ok(InputFormat::Tsv),
        Some("md" | "markdown") => Ok(InputFormat::Markdown),
        Some("rtf") => Ok(InputFormat::Rtf),
        Some("odt") => Ok(InputFormat::Odt),
        Some("pptx") => Ok(InputFormat::Pptx),
        Some("png" | "jpg" | "jpeg" | "tif" | "tiff") => Ok(InputFormat::Image),
        Some(e) => Err(SdsError::UnsupportedFormat(e.to_string())),
        None => Err(SdsError::UnsupportedFormat("(no extension)".to_string())),
    }
}

pub async fn extract_text(path: &Path) -> Result<String, SdsError> {
    extract_text_limited(path, DEFAULT_MAX_LLM_CHARS).await
}

/// Detect the language of a document by extracting a small text sample and running heuristics.
///
/// Uses the first 5 000 characters — sufficient for language detection without a full extraction.
/// Returns an error only if the file cannot be read or has an unsupported format.
pub async fn detect_language_from_file(path: &Path) -> Result<crate::language::Language, SdsError> {
    let sample = extract_text_limited(path, 5_000).await?;
    Ok(crate::language::detect_language(&sample))
}

/// [`crate::language::detect_other_language`] on the same sample of a file.
pub async fn detect_other_language_from_file(
    path: &Path,
) -> Result<Option<&'static str>, SdsError> {
    let sample = extract_text_limited(path, 20_000).await?;
    Ok(crate::language::detect_other_language(&sample))
}

/// [`crate::language::detect_other_language`] on an HTML page.
pub async fn detect_other_language_from_url(url: &str) -> Result<Option<&'static str>, SdsError> {
    let sample = extract_text_from_url_limited(url, 20_000).await?;
    Ok(crate::language::detect_other_language(&sample))
}

/// Detect the language of an HTML page fetched from a URL.
pub async fn detect_language_from_url(url: &str) -> Result<crate::language::Language, SdsError> {
    let sample = extract_text_from_url_limited(url, 5_000).await?;
    Ok(crate::language::detect_language(&sample))
}

/// Like [`extract_text`] but truncates to `max_chars` after cleaning.
pub async fn extract_text_limited(path: &Path, max_chars: usize) -> Result<String, SdsError> {
    let input_format = detect_format(path)?;
    let size_limit = match &input_format {
        InputFormat::Txt
        | InputFormat::Html
        | InputFormat::Csv
        | InputFormat::Tsv
        | InputFormat::Markdown
        | InputFormat::Rtf => MAX_TEXT_INPUT_BYTES,
        _ => MAX_BINARY_INPUT_BYTES,
    };
    let file_size = std::fs::metadata(path)
        .map_err(|e| SdsError::Extract(format!("file stat failed: {e}")))?
        .len();
    if file_size > size_limit {
        return Err(SdsError::Extract(format!(
            "input file too large ({} bytes, limit {} MB)",
            file_size,
            size_limit / 1024 / 1024
        )));
    }
    let raw = match input_format {
        InputFormat::Pdf => extract_pdf_text(path).await?,
        InputFormat::Url => {
            return Err(SdsError::Extract(
                "Use extract_text_from_url() for URL inputs".to_string(),
            ));
        }
        format => {
            let path = path.to_path_buf();
            tokio::task::spawn_blocking(move || extract_file_text(&format, &path))
                .await
                .unwrap_or_else(|e| Err(SdsError::Extract(e.to_string())))?
        }
    };
    Ok(clean_extracted_text(&raw, max_chars))
}

/// The words of a PDF or an image with their places, in the form that
/// [`chemilva_sds::extract_pages`] reads. Words that OCR read carry its
/// confidence, so that a doubtful amount stays out of a draft.
pub async fn extract_words(path: &Path) -> Result<Vec<Page>, SdsError> {
    let format = detect_format(path)?;
    if !matches!(format, InputFormat::Pdf | InputFormat::Image) {
        return Err(SdsError::UnsupportedFormat(
            "places are known for PDF and image files only".into(),
        ));
    }
    let path = path.to_path_buf();
    tokio::task::spawn_blocking(move || match format {
        InputFormat::Pdf => pdf_words(&path),
        _ => ocr::image_words(&path),
    })
    .await
    .unwrap_or_else(|e| Err(SdsError::Extract(e.to_string())))
}

/// Every format that is read from a file without further tools, and images.
fn extract_file_text(format: &InputFormat, path: &Path) -> Result<String, SdsError> {
    match format {
        InputFormat::Docx => extract_text_from_docx(path),
        InputFormat::Xlsx => extract_text_from_xlsx(path),
        InputFormat::Odt => super::office::odt_text(path),
        InputFormat::Pptx => super::office::pptx_text(path),
        InputFormat::Image => ocr::read_image(path),
        InputFormat::Txt | InputFormat::Markdown => read_decoded(path),
        InputFormat::Html => Ok(extract_text_from_html_str(&read_decoded(path)?)),
        InputFormat::Csv => delimited_text(&read_decoded(path)?, b','),
        InputFormat::Tsv => delimited_text(&read_decoded(path)?, b'\t'),
        InputFormat::Rtf => super::rtf::text(&read_bytes(path)?)
            .ok_or_else(|| SdsError::Extract("not an RTF document".into())),
        InputFormat::Pdf | InputFormat::Url => Err(SdsError::Extract(
            "this format is not read from a local file here".into(),
        )),
    }
}

fn read_bytes(path: &Path) -> Result<Vec<u8>, SdsError> {
    std::fs::read(path).map_err(|e| SdsError::Extract(e.to_string()))
}

fn read_decoded(path: &Path) -> Result<String, SdsError> {
    Ok(super::decode::decode_text(&read_bytes(path)?))
}

/// Non-empty cells of each record, tab-separated like spreadsheet rows.
fn delimited_text(text: &str, delimiter: u8) -> Result<String, SdsError> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut reader = csv::ReaderBuilder::new()
        .delimiter(delimiter)
        // TSV has no quoting convention.
        .quoting(delimiter != b'\t')
        .has_headers(false)
        .flexible(true)
        .from_reader(text.as_bytes());
    let mut out = String::new();
    for record in reader.records() {
        let record = record.map_err(|e| SdsError::Extract(format!("delimited text: {e}")))?;
        let cells: Vec<&str> = record.iter().filter(|c| !c.is_empty()).collect();
        if !cells.is_empty() {
            out.push_str(&cells.join("\t"));
            out.push('\n');
        }
    }
    Ok(out)
}

/// Clean and condense raw extracted text before sending to the LLM.
///
/// Three passes:
///   1. Remove separator lines, collapse blank runs, strip control chars.
///   2. Deduplicate repeated short lines (PDF page headers/footers).
///   3. Truncate to `max_chars` at a UTF-8 char boundary.
pub fn clean_extracted_text(text: &str, max_chars: usize) -> String {
    // Pass 1 — noise removal
    let mut out = String::with_capacity(text.len().min(max_chars + 1024));
    let mut blank_run = 0usize;

    for line in text.lines() {
        let trimmed = line.trim();

        // Drop control characters and zero-width spaces but keep CJK / Latin content
        let trimmed: String = trimmed.chars().filter(|&c| c >= ' ' || c == '\t').collect();
        let trimmed = trimmed.trim();

        // Drop lines that are purely visual separators (─━=─-*•· etc.)
        if !trimmed.is_empty()
            && trimmed.chars().all(|c| {
                matches!(
                    c,
                    '-' | '='
                        | '_'
                        | '*'
                        | '─'
                        | '━'
                        | '╌'
                        | '╍'
                        | '┄'
                        | '┅'
                        | '┈'
                        | '┉'
                        | '╴'
                        | '╶'
                        | '╸'
                        | '·'
                        | '•'
                        | '~'
                        | '/'
                        | '\\'
                        | '|'
                        | '+'
                        | '#'
                )
            })
            && trimmed.chars().count() >= 3
        {
            continue;
        }

        if trimmed.is_empty() {
            blank_run += 1;
            if blank_run <= 1 {
                out.push('\n');
            }
        } else {
            blank_run = 0;
            out.push_str(trimmed);
            out.push('\n');
        }
    }

    // Pass 2 — deduplicate repeated short lines (page headers / footers)
    // Any non-empty line ≤ 80 chars appearing 4+ times is treated as a repeated header/footer.
    // Threshold is 4 (not 3) because a value can legitimately appear 3 times in an SDS:
    // e.g. the same phone number may be listed for 電話番号, 緊急時の電話番号, and FAX番号.
    // Empty lines (paragraph separators) are never deduplicated.
    {
        let mut freq: HashMap<String, usize> = HashMap::new();
        for line in out.lines() {
            // Blank lines are structural separators — always pass them through.
            if !line.is_empty() && line.len() <= 80 {
                *freq.entry(line.to_string()).or_default() += 1;
            }
        }
        let mut first_seen: HashSet<String> = HashSet::new();
        let mut deduped = String::with_capacity(out.len());
        for line in out.lines() {
            let count = freq.get(line).copied().unwrap_or(1);
            if !line.is_empty() && line.len() <= 80 && count >= 4 {
                if first_seen.insert(line.to_string()) {
                    deduped.push_str(line);
                    deduped.push('\n');
                }
            } else {
                deduped.push_str(line);
                deduped.push('\n');
            }
        }
        out = deduped;
    }

    // Pass 3 — truncate to max_chars (counted in Unicode scalar values, not bytes)
    // so that Japanese/CJK text is not cut at 1/3 of the intended character limit.
    if out.chars().count() > max_chars {
        let byte_offset = out
            .char_indices()
            .nth(max_chars)
            .map(|(i, _)| i)
            .unwrap_or(out.len());
        out.truncate(byte_offset);
        out.push_str("\n[テキスト省略]\n");
    }

    out
}

pub fn extract_text_from_docx(path: &Path) -> Result<String, SdsError> {
    super::docx_text::body_text(path)
}

pub fn extract_text_from_xlsx(path: &Path) -> Result<String, SdsError> {
    use elixcee::reader::{read_workbook, SheetCell};
    let path = path
        .to_str()
        .ok_or_else(|| SdsError::Extract("xlsx path is not UTF-8".into()))?;
    let sheets =
        read_workbook(path).map_err(|e| SdsError::Extract(format!("xlsx open failed: {e}")))?;
    // Only an `.ods` cell says itself that it is a date; in the other formats a
    // date stays the serial number it is stored as.
    let ods = path.to_ascii_lowercase().ends_with(".ods");
    let mut out = String::new();
    for sheet in sheets {
        let formats = sheet.cell_number_formats;
        let mut cells: Vec<_> = sheet.cells.into_iter().collect();
        cells.sort_unstable_by_key(|(position, _)| *position);
        for row in cells.chunk_by(|a, b| a.0 .0 == b.0 .0) {
            let texts: Vec<String> = row
                .iter()
                .map(|(position, cell)| {
                    let date = formats.get(position).filter(|_| ods);
                    match cell {
                        SheetCell::Integer(n) => {
                            date_text(*n as f64, date).unwrap_or_else(|| n.to_string())
                        }
                        SheetCell::Float(v) => date_text(*v, date).unwrap_or_else(|| v.to_string()),
                        SheetCell::Str(s) => s.to_string(),
                        SheetCell::Bool(b) => b.to_string(),
                        SheetCell::Error(e) => e.to_string(),
                    }
                })
                .filter(|s| !s.is_empty())
                .collect();
            if !texts.is_empty() {
                out.push_str(&texts.join("\t"));
                out.push('\n');
            }
        }
    }
    Ok(out)
}

/// An Excel serial number as the date or time that `format`, one of those
/// elixcee gives an `.ods` cell, says it is.
fn date_text(serial: f64, format: Option<&String>) -> Option<String> {
    let seconds = (serial * 86_400.0).round() as i64;
    let (days, time) = (seconds.div_euclid(86_400), seconds.rem_euclid(86_400));
    let clock = |hours| format!("{hours:02}:{:02}:{:02}", time / 60 % 60, time % 60);
    match format?.as_str() {
        "yyyy-mm-dd" => Some(date_of_serial(days)),
        "yyyy-mm-dd hh:mm:ss" => Some(format!("{}T{}", date_of_serial(days), clock(time / 3600))),
        "hh:mm:ss" => Some(clock(time / 3600)),
        "[h]:mm:ss" => Some(clock(seconds / 3600)),
        _ => None,
    }
}

/// The date of a serial in the 1900 system, which counts a 1900-02-29.
fn date_of_serial(serial: i64) -> String {
    // Howard Hinnant's `civil_from_days`; serial 25569 is 1970-01-01.
    let z = serial + i64::from(serial < 61) - 25_569 + 719_468;
    let (era, doe) = (z.div_euclid(146_097), z.rem_euclid(146_097));
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ods_serials_are_written_as_dates_and_times() {
        let text = |serial, format: &str| date_text(serial, Some(&format.to_string()));
        assert_eq!(text(45322.0, "yyyy-mm-dd").unwrap(), "2024-01-31");
        assert_eq!(text(1.0, "yyyy-mm-dd").unwrap(), "1900-01-01");
        assert_eq!(
            text(45_322.545_138_888_89, "yyyy-mm-dd hh:mm:ss").unwrap(),
            "2024-01-31T13:05:00"
        );
        assert_eq!(text(8.5 / 24.0, "hh:mm:ss").unwrap(), "08:30:00");
        assert_eq!(text(1.5, "[h]:mm:ss").unwrap(), "36:00:00");
        assert_eq!(text(0.25, "0%"), None);
    }

    #[test]
    fn separator_lines_are_dropped() {
        let input = "Section 1\n---\nContent\n===\nMore content\n";
        let result = clean_extracted_text(input, 1000);
        assert!(!result.contains("---"));
        assert!(!result.contains("==="));
        assert!(result.contains("Section 1"));
        assert!(result.contains("Content"));
    }

    #[test]
    fn multiple_blank_lines_collapse_to_one() {
        let input = "Line A\n\n\n\nLine B\n";
        let result = clean_extracted_text(input, 1000);
        // Should have at most one blank line between A and B
        assert!(!result.contains("\n\n\n"));
        assert!(result.contains("Line A"));
        assert!(result.contains("Line B"));
    }

    #[test]
    fn cjk_content_passes_through() {
        let input = "第1節 化学品の名称\n製品名：テスト化学物質\n";
        let result = clean_extracted_text(input, 1000);
        assert!(result.contains("第1節"));
        assert!(result.contains("テスト化学物質"));
    }

    #[test]
    fn truncation_lands_on_utf8_boundary() {
        let input: String = "あ".repeat(100);
        let result = clean_extracted_text(&input, 10);
        assert!(std::str::from_utf8(result.as_bytes()).is_ok());
    }

    #[test]
    fn repeated_header_lines_deduplicated() {
        let header = "Company Inc. SDS";
        let mut input = String::new();
        for i in 0..10 {
            input.push_str(header);
            input.push('\n');
            input.push_str(&format!("Section {i} content\n"));
        }
        let result = clean_extracted_text(&input, 10_000);
        let count = result.matches(header).count();
        assert_eq!(count, 1, "header appeared {count} times, expected 1");
    }

    #[test]
    fn short_non_repeated_lines_kept() {
        let input = "Line A\nLine B\nLine C\n";
        let result = clean_extracted_text(input, 1000);
        assert!(result.contains("Line A"));
        assert!(result.contains("Line B"));
        assert!(result.contains("Line C"));
    }

    /// Bug 1: blank-line paragraph separators must survive Pass 2 deduplication.
    /// With the unfixed code, `""` is counted in freq and hits threshold ≥ 4 when
    /// there are 5+ sections, causing all but the first blank line to be silently dropped.
    #[test]
    fn blank_lines_not_removed_by_dedup() {
        // 5 sections separated by blank lines → 4 blank lines total in freq
        let input = "Section A content\n\nSection B content\n\nSection C content\n\nSection D content\n\nSection E content\n";
        let result = clean_extracted_text(input, 10_000);
        assert!(
            result.contains("Section A content\n\nSection B content"),
            "blank line separator between A and B was removed; result: {result:?}"
        );
        assert!(
            result.contains("Section B content\n\nSection C content"),
            "blank line separator between B and C was removed; result: {result:?}"
        );
    }

    /// Bug 2: short values that legitimately repeat (e.g. Japanese hazard classifications)
    /// must NOT be deduplicated.  "該当区分なし" appears once per hazard class in a real
    /// SDS — deduping to 1 occurrence destroys hazard classification data.
    /// Also exercises Bug 3 (byte-length vs char-count): "該当区分なし" is 6 CJK chars
    /// = 18 UTF-8 bytes, well within 80 chars but would only be caught if char count is used.
    #[test]
    fn short_repeated_values_preserved() {
        let repeated = "該当区分なし";
        let mut input = String::new();
        for i in 0..8 {
            input.push_str(&format!("危険有害性クラス{i}: {repeated}\n"));
        }
        let result = clean_extracted_text(&input, 10_000);
        let count = result.matches(repeated).count();
        assert_eq!(
            count, 8,
            "short repeated value appeared {count} times, expected 8"
        );
    }
}
