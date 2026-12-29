//! Official wording of hazard and precautionary statements, signal words and
//! safety data sheet headings, as published. Nothing is translated or composed
//! here: a code or language the sources do not give returns `None`.
//!
//! Sources: CLP Regulation (EC) 1272/2008 (consolidated 2025-09-01), REACH Annex
//! II (Regulation (EU) 2020/878) and, for Japanese, the MHLW provisional
//! translation of UN GHS Rev.10 annex 3. `ja` is therefore the UN wording and
//! the other languages are the EU wording, which differ in places.

use crate::Error;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::sync::LazyLock;

/// Languages with statement texts. Irish (`ga`) has no signal words or headings.
pub const STATEMENT_LANGUAGES: [&str; 25] = [
    "bg", "cs", "da", "de", "el", "en", "es", "et", "fi", "fr", "ga", "hr", "hu", "it", "ja", "lt",
    "lv", "mt", "nl", "pl", "pt", "ro", "sk", "sl", "sv",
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
/// from REACH Annex II, in an EU language. There is no Japanese text.
pub fn sds_heading(number: &str, lang: &str) -> Result<Option<&'static str>, Error> {
    Ok(DATA
        .headings
        .get(&language(lang)?)
        .and_then(|titles| titles.get(number.trim()))
        .map(String::as_str))
}
