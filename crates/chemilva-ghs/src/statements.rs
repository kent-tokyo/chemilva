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
use std::collections::BTreeMap;
use std::sync::LazyLock;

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

#[derive(Deserialize)]
struct Data {
    statements: BTreeMap<String, BTreeMap<String, String>>,
    signal_words: BTreeMap<String, BTreeMap<String, String>>,
    headings: BTreeMap<String, BTreeMap<String, String>>,
}

static DATA: LazyLock<Data> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../data/statements.json")).expect("bundled statements")
});

fn language(lang: &str) -> Result<String, Error> {
    let lang = lang.to_ascii_lowercase();
    if STATEMENT_LANGUAGES.contains(&lang.as_str()) {
        Ok(lang)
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
    let code: String = code.chars().filter(|c| !c.is_whitespace()).collect();
    Ok(DATA
        .statements
        .get(&code)
        .and_then(|texts| texts.get(&lang))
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
        .get(&language(lang)?)
        .and_then(|words| words.get(key))
        .map(String::as_str))
}

/// The title of a safety data sheet section (`"2"`) or subsection (`"2.2"`)
/// from REACH Annex II in an EU language, or a section title in `ko` or `zh-tw`.
/// There is no Japanese text.
pub fn sds_heading(number: &str, lang: &str) -> Result<Option<&'static str>, Error> {
    Ok(DATA
        .headings
        .get(&language(lang)?)
        .and_then(|titles| titles.get(number.trim()))
        .map(String::as_str))
}

/// Fold full-width ASCII, drop spaces and a final full stop, ignore case.
fn comparable(text: &str) -> String {
    let folded: String = text
        .chars()
        .map(|c| match c {
            '\u{FF01}'..='\u{FF5E}' => char::from_u32(c as u32 - 0xFEE0).unwrap_or(c),
            _ => c,
        })
        .filter(|c| !c.is_whitespace())
        .flat_map(char::to_lowercase)
        .collect();
    folded.trim_end_matches(['.', '。']).into()
}

/// Whether two statement texts differ only in spacing, case, width or the final
/// full stop.
pub fn same_statement_text(a: &str, b: &str) -> bool {
    comparable(a) == comparable(b)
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

/// The language of a safety data sheet (an EU language, `ko` or `zh-tw`), told by
/// the section titles it prints. `None` unless one language has at least four of the sixteen titles
/// and more than every other language. Japanese is not detected.
pub fn detect_sds_language(text: &str) -> Option<&'static str> {
    let folded = |s: &str| {
        s.split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase()
    };
    let text = folded(text);
    let mut best = None;
    let (mut first, mut second) = (0, 0);
    for lang in STATEMENT_LANGUAGES {
        let Some(titles) = DATA.headings.get(lang) else {
            continue;
        };
        let found = (1..=16)
            .filter_map(|n| titles.get(&n.to_string()))
            .filter(|title| text.contains(&folded(title.trim_end_matches('.'))))
            .count();
        if found > first {
            (second, first, best) = (first, found, Some(lang));
        } else if found > second {
            second = found;
        }
    }
    best.filter(|_| first >= 4 && first > second)
}
