//! Official wording of hazard and precautionary statements, signal words and
//! safety data sheet headings, as published. Nothing is translated or composed
//! here: a code or language the sources do not give returns `None`.
//!
//! Sources: CLP Regulation (EC) 1272/2008 (consolidated 2025-09-01) and REACH
//! Annex II (Regulation (EU) 2020/878) for the EU languages; the MHLW
//! provisional translation of UN GHS Rev.7 annex 3 for `ja`; the Korean
//! Ministry of Employment and Labor notice on classification and MSDS for `ko`;
//! Taiwan OSHA's Traditional Chinese UN GHS annexes for `zh-tw`. They differ in
//! places, as do the codes each one covers.

use crate::Error;
use serde::Deserialize;
use serde_json::value::RawValue;
use std::borrow::Cow;
use std::collections::BTreeMap;
use std::sync::{LazyLock, OnceLock};

/// Languages with statement texts. Irish (`ga`) has no signal words or headings.
pub const STATEMENT_LANGUAGES: [&str; 27] = [
    "bg", "cs", "da", "de", "el", "en", "es", "et", "fi", "fr", "ga", "hr", "hu", "it", "ja", "ko",
    "lt", "lv", "mt", "nl", "pl", "pt", "ro", "sk", "sl", "sv", "zh-tw",
];

/// The signal word of a label.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Signal {
    Danger,
    Warning,
}

impl std::str::FromStr for Signal {
    type Err = Error;

    fn from_str(s: &str) -> Result<Self, Error> {
        match s.to_ascii_lowercase().as_str() {
            "danger" => Ok(Self::Danger),
            "warning" => Ok(Self::Warning),
            _ => Err(Error("unknown signal word; use danger or warning".into())),
        }
    }
}

/// The published document a text comes from.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, serde::Serialize)]
#[non_exhaustive]
pub struct TextSource {
    pub title: String,
    pub url: String,
    /// The day the file was fetched.
    #[serde(default)]
    pub retrieved: String,
}

#[derive(Deserialize)]
struct SourceEntry {
    file: String,
    title: String,
    url: String,
    /// Set where it differs from the day of the rest.
    retrieved: Option<String>,
}

#[derive(Deserialize)]
struct Data {
    retrieved: String,
    sources: Vec<SourceEntry>,
    /// By code. A code's texts in the other languages are read when one of them
    /// is first asked for: all of them together cost far more than one code.
    #[serde(borrow)]
    statements: BTreeMap<&'static str, Statement>,
    signal_words: BTreeMap<String, BTreeMap<String, String>>,
    headings: BTreeMap<String, BTreeMap<String, String>>,
    /// Other published spellings of a title, used only to recognise a language.
    heading_aliases: BTreeMap<String, BTreeMap<String, String>>,
}

/// The texts of one code by language, unread until asked for.
#[derive(Deserialize)]
#[serde(transparent)]
struct Statement {
    #[serde(borrow)]
    text: &'static RawValue,
    #[serde(skip)]
    read: OnceLock<BTreeMap<String, String>>,
}

impl Statement {
    fn texts(&self) -> &BTreeMap<String, String> {
        self.read
            .get_or_init(|| serde_json::from_str(self.text.get()).expect("bundled statements"))
    }
}

static DATA: LazyLock<Data> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../data/statements.json")).expect("bundled statements")
});

fn language(lang: &str) -> Result<&'static str, Error> {
    if let Some(known) = STATEMENT_LANGUAGES
        .into_iter()
        .find(|known| known.eq_ignore_ascii_case(lang))
    {
        Ok(known)
    } else {
        Err(Error(format!(
            "unknown language; use one of {}",
            STATEMENT_LANGUAGES.join(", ")
        )))
    }
}

/// The text of a statement code such as `H225`, `EUH066` or `P305+P351+P338`.
///
/// Spaces in the code are ignored. A combined code is found only when the source
/// prints that combination; its parts are never joined here. Blanks such as `…`
/// or `<…>` are returned as published.
///
/// An unknown language is an error; a code without a text is `Ok(None)`.
pub fn statement(code: &str, lang: &str) -> Result<Option<&'static str>, Error> {
    let lang = language(lang)?;
    let code: Cow<str> = if code.chars().any(char::is_whitespace) {
        code.chars().filter(|c| !c.is_whitespace()).collect()
    } else {
        code.into()
    };
    Ok(DATA
        .statements
        .get(code.as_ref())
        .and_then(|statement| statement.texts().get(lang))
        .map(String::as_str))
}

/// The signal word in one language.
pub fn signal_word(signal: Signal, lang: &str) -> Result<Option<&'static str>, Error> {
    let key = match signal {
        Signal::Danger => "danger",
        Signal::Warning => "warning",
    };
    Ok(DATA
        .signal_words
        .get(language(lang)?)
        .and_then(|words| words.get(key))
        .map(String::as_str))
}

/// The title of a safety data sheet section (`"2"`) or subsection (`"2.2"`)
/// from REACH Annex II in an EU language, or a section title in `ja` (JIS Z
/// 7253:2019, as listed by MHLW), `ko` or `zh-tw`.
pub fn sds_heading(number: &str, lang: &str) -> Result<Option<&'static str>, Error> {
    Ok(DATA
        .headings
        .get(language(lang)?)
        .and_then(|titles| titles.get(number.trim()))
        .map(String::as_str))
}

fn source(file: &str) -> Option<TextSource> {
    DATA.sources
        .iter()
        .find(|s| s.file == file)
        .map(|s| TextSource {
            title: s.title.clone(),
            url: s.url.clone(),
            retrieved: s
                .retrieved
                .clone()
                .unwrap_or_else(|| DATA.retrieved.clone()),
        })
}

/// The document, with its version in the title, that the statement texts of a
/// language come from. The languages follow different GHS revisions.
pub fn statement_source(lang: &str) -> Result<TextSource, Error> {
    let file = match language(lang)? {
        "ja" => "ja-annex3.pdf",
        "ko" => "ko-annex2.pdf, ko-annex4.pdf",
        "zh-tw" => "zh-tw-annex3.pdf, zh-tw-annex4.pdf",
        _ => "clp",
    };
    source(file).ok_or_else(|| Error("the bundled data names no source".into()))
}

/// The document the SDS section titles of a language come from; `None` for
/// Irish, which has no titles.
pub fn heading_source(lang: &str) -> Result<Option<TextSource>, Error> {
    let file = match language(lang)? {
        "ga" => return Ok(None),
        "ja" => "ja-sds.pdf",
        "ko" => "ko-annex2.pdf, ko-annex4.pdf",
        "zh-tw" => "zh-tw-annex3.pdf, zh-tw-annex4.pdf",
        _ => "reach",
    };
    Ok(source(file))
}

/// The languages that have a text for a statement code.
pub fn statement_languages(code: &str) -> Vec<&'static str> {
    let code: String = code.chars().filter(|c| !c.is_whitespace()).collect();
    let Some(texts) = DATA.statements.get(code.as_str()).map(Statement::texts) else {
        return Vec::new();
    };
    STATEMENT_LANGUAGES
        .into_iter()
        .filter(|lang| texts.contains_key(*lang))
        .collect()
}

/// Fold full-width ASCII, drop spaces and a final full stop, ignore case.
fn comparable(text: &str) -> impl Iterator<Item = char> {
    // A full stop may be written full-width, and spaces may stand around it.
    text.trim_end_matches(|c: char| c.is_whitespace() || matches!(c, '.' | '。' | '．'))
        .chars()
        .map(|c| match c {
            '\u{FF01}'..='\u{FF5E}' => char::from_u32(c as u32 - 0xFEE0).unwrap_or(c),
            _ => c,
        })
        .filter(|c| !c.is_whitespace())
        .flat_map(char::to_lowercase)
}

/// Whether two statement texts differ only in spacing, case, width or the final
/// full stop.
pub fn same_statement_text(a: &str, b: &str) -> bool {
    a == b || comparable(a).eq(comparable(b))
}

/// Whether a statement text leaves something for the author to fill in or
/// choose: `…`, `<state route of exposure>`, an optional part in `[ ]` or
/// `【 】`, or a parenthesised instruction such as `（…を記載する）` or `（…說明…）`.
///
/// Alternatives set apart only by `/` are not detected.
pub fn has_blank(text: &str) -> bool {
    let pair = |open: char, close: char| text.find(open).is_some_and(|i| text[i..].contains(close));
    text.contains('…')
        || text.contains("...")
        || text.contains("．．．")
        || pair('<', '>')
        || pair('[', ']')
        || pair('［', '］')
        || pair('【', '】')
        || text.split('（').skip(1).any(|part| {
            let inside = part.split('）').next().unwrap_or_default();
            ["記載する", "挙げる", "說明"]
                .iter()
                .any(|word| inside.contains(word))
        })
}

/// The parts of a published text that [`has_blank`] reports, as byte ranges.
fn blank_spans(text: &str) -> Vec<(usize, usize)> {
    let mut spans = Vec::new();
    for mark in ["…", "...", "．．．"] {
        spans.extend(text.match_indices(mark).map(|(i, m)| (i, i + m.len())));
    }
    for (open, close) in [
        ('<', '>'),
        ('[', ']'),
        ('［', '］'),
        ('【', '】'),
        ('（', '）'),
    ] {
        let mut starts = Vec::new();
        for (i, c) in text.char_indices() {
            if c == open {
                starts.push(i);
            } else if c == close
                && let Some(start) = starts.pop()
            {
                let end = i + c.len_utf8();
                // A parenthesis is a blank only where it instructs the author.
                if open != '（' || has_blank(&text[start..end]) {
                    spans.push((start, end));
                }
            }
        }
    }
    spans.sort_unstable();
    spans
}

/// Whether `printed` is `published` with its blanks filled in: the fixed parts
/// of the published text appear in order, at the same start and end. What was
/// written into the blanks is not judged.
pub(crate) fn fills_blanks(published: &str, printed: &str) -> bool {
    let spans = blank_spans(published);
    if spans.is_empty() || has_blank(printed) {
        return false;
    }
    let mut fixed = Vec::new();
    let mut at = 0;
    for (start, end) in spans {
        if start > at {
            fixed.push(&published[at..start]);
        }
        at = at.max(end);
    }
    fixed.push(&published[at..]);
    let fixed: Vec<String> = fixed.iter().map(|p| comparable(p).collect()).collect();
    // Too little fixed wording says nothing about what was printed.
    if fixed.iter().map(|p| p.chars().count()).sum::<usize>() < 4 {
        return false;
    }
    let printed: String = comparable(printed).collect();
    let starts_fixed = blank_spans(published).first().is_some_and(|&(s, _)| s > 0);
    if starts_fixed && !printed.starts_with(&fixed[0]) {
        return false;
    }
    let ends_fixed = fixed.last().is_some_and(|p| !p.is_empty());
    if ends_fixed && !fixed.last().is_some_and(|p| printed.ends_with(p)) {
        return false;
    }
    let mut rest = printed.as_str();
    fixed.iter().all(|part| match rest.find(part.as_str()) {
        Some(i) => {
            rest = &rest[i + part.len()..];
            true
        }
        None => false,
    })
}

/// Lowercase, fold full-width ASCII and drop all whitespace, so that titles
/// spaced out by a PDF or OCR still match.
fn folded(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            '\u{FF01}'..='\u{FF5E}' => char::from_u32(c as u32 - 0xFEE0).unwrap_or(c),
            _ => c,
        })
        .filter(|c| !c.is_whitespace())
        .flat_map(char::to_lowercase)
        .collect()
}

/// The section numbers (`1` to `16`) whose published title `text` contains.
fn sections_found(text: &str, lang: &str) -> Vec<u8> {
    let Some(titles) = DATA.headings.get(lang) else {
        return Vec::new();
    };
    let aliases = DATA.heading_aliases.get(lang);
    (1..=16u8)
        .filter(|n| {
            let number = n.to_string();
            [titles.get(&number), aliases.and_then(|a| a.get(&number))]
                .into_iter()
                .flatten()
                .any(|title| text.contains(&folded(title.trim_end_matches('.'))))
        })
        .collect()
}

/// Which of the sixteen SDS section titles a text prints in one language.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[non_exhaustive]
pub struct HeadingCheck {
    pub language: String,
    pub found: Vec<u8>,
    pub missing: Vec<u8>,
}

/// Look for the published section titles of `lang` in `text`. A missing number
/// means the title is not printed in this wording, not that the section is
/// absent: suppliers may word titles differently. A language without titles
/// (`ga`) is an error.
pub fn check_sds_headings(text: &str, lang: &str) -> Result<HeadingCheck, Error> {
    let lang = language(lang)?;
    if !DATA.headings.contains_key(lang) {
        return Err(Error(format!("no section titles for {lang}")));
    }
    let found = sections_found(&folded(text), lang);
    Ok(HeadingCheck {
        missing: (1..=16).filter(|n| !found.contains(n)).collect(),
        found,
        language: lang.to_string(),
    })
}

/// How [`detect_language`] told the language.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum DetectedBy {
    /// Published SDS section titles.
    Headings,
    /// The writing system: kana, Hangul or Chinese characters.
    Script,
}

/// The language of a text and why.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[non_exhaustive]
pub struct Detection {
    /// A code of [`STATEMENT_LANGUAGES`], or `zh-cn` or `zh` from the script.
    pub language: &'static str,
    pub evidence: DetectedBy,
    /// Section titles found in that language.
    pub headings_matched: usize,
    /// Other languages that print at least four titles, as in a sheet in two
    /// languages.
    pub also: Vec<&'static str>,
}

/// Languages with at least four section titles in `text`, most titles first.
fn by_headings(text: &str) -> Vec<(usize, &'static str)> {
    let text = folded(text);
    let mut counts: Vec<_> = STATEMENT_LANGUAGES
        .into_iter()
        .map(|lang| (sections_found(&text, lang).len(), lang))
        .filter(|(n, _)| *n >= 4)
        .collect();
    counts.sort_by_key(|&(n, _)| std::cmp::Reverse(n));
    counts
}

// Characters that differ between the two writing systems, pairwise.
const SIMPLIFIED: &str = "国语时书来这过东样从实动产问给长发规药标剂险质现处须经联则级为与对气无变数间应关\
护触储运废热风体肤灭紧职业个签识别类学称电话当码厂层损伤会导严环远离闭温盖设备镜医师脱烟雾响场区积压缩释稳条碱盐铁铜铅镉铬镍汇总结论阅读仅认让请";
const TRADITIONAL: &str = "國語時書來這過東樣從實動產問給長發規藥標劑險質現處須經聯則級為與對氣無變數間應關\
護觸儲運廢熱風體膚滅緊職業個簽識別類學稱電話當碼廠層損傷會導嚴環遠離閉溫蓋設備鏡醫師脫煙霧響場區積壓縮釋穩條鹼鹽鐵銅鉛鎘鉻鎳匯總結論閱讀僅認讓請";

/// How many characters of `text` are written only in simplified and only in
/// traditional Chinese, from a short list of characters common in data sheets.
pub fn chinese_characters(text: &str) -> (usize, usize) {
    let score = |set: &str| text.chars().filter(|&c| set.contains(c)).count();
    (score(SIMPLIFIED), score(TRADITIONAL))
}

/// The language a writing system shows: `ja` (kana), `ko` (Hangul), or, for at
/// least 20 Chinese characters, `zh-cn` or `zh-tw`. `zh` where the characters
/// do not tell the two apart: fewer than three more of one than of the other,
/// or not more than twice as many. `None` for other scripts.
pub fn script_language(text: &str) -> Option<&'static str> {
    let count = |range: fn(char) -> bool| text.chars().filter(|&c| range(c)).count();
    if count(|c| matches!(c, '\u{3040}'..='\u{30FF}')) > 5 {
        return Some("ja");
    }
    if count(|c| matches!(c, '\u{AC00}'..='\u{D7A3}')) > 5 {
        return Some("ko");
    }
    if count(|c| matches!(c, '\u{4E00}'..='\u{9FFF}' | '\u{F900}'..='\u{FAFF}')) < 20 {
        return None;
    }
    let (simplified, traditional) = chinese_characters(text);
    let clear = |more: usize, less: usize| more >= less + 3 && more > 2 * less;
    Some(if clear(simplified, traditional) {
        "zh-cn"
    } else if clear(traditional, simplified) {
        "zh-tw"
    } else {
        "zh"
    })
}

/// The language of a safety data sheet: by its section titles when one language
/// has at least four of them and more than every other, otherwise by its
/// writing system. `None` when neither tells; Latin, Greek and Cyrillic text
/// without enough titles is never assumed to be English.
pub fn detect_language(text: &str) -> Option<Detection> {
    let counts = by_headings(text);
    match counts.as_slice() {
        [(first, lang), rest @ ..] if rest.first().is_none_or(|(n, _)| n < first) => {
            Some(Detection {
                language: lang,
                evidence: DetectedBy::Headings,
                headings_matched: *first,
                also: rest.iter().map(|(_, l)| *l).collect(),
            })
        }
        _ => script_language(text).map(|language| Detection {
            language,
            evidence: DetectedBy::Script,
            headings_matched: counts
                .iter()
                .find(|(_, l)| *l == language)
                .map_or(0, |(n, _)| *n),
            also: counts
                .iter()
                .map(|(_, l)| *l)
                .filter(|l| *l != language)
                .collect(),
        }),
    }
}

/// The language of a safety data sheet told by its section titles only; see
/// [`detect_language`].
pub fn detect_sds_language(text: &str) -> Option<&'static str> {
    detect_language(text)
        .filter(|d| d.evidence == DetectedBy::Headings)
        .map(|d| d.language)
}

#[cfg(test)]
mod tests {
    use super::{SIMPLIFIED, TRADITIONAL};

    #[test]
    fn character_lists_pair_up_and_do_not_overlap() {
        let pairs: Vec<_> = SIMPLIFIED.chars().zip(TRADITIONAL.chars()).collect();
        assert_eq!(SIMPLIFIED.chars().count(), TRADITIONAL.chars().count());
        for (s, t) in pairs {
            assert!(s != t, "{s} is the same in both");
            assert!(!TRADITIONAL.contains(s), "{s}");
            assert!(!SIMPLIFIED.contains(t), "{t}");
        }
    }
}

#[cfg(test)]
mod statement_tests {
    use super::*;

    #[test]
    fn every_bundled_statement_can_be_read() {
        assert!(DATA.statements.len() > 200);
        assert!(DATA.statements.values().all(|s| !s.texts().is_empty()));
    }
}
