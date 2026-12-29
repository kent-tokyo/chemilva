//! H and P statement texts of MHLW exchange-format JSON against the published
//! wording. A difference is reported for review; it is not called an error,
//! because a supplier may complete or qualify a statement.

use crate::Error;
use chemilva_ghs::{has_blank, same_statement_text, statement};
use serde::Serialize;
use serde_json::Value;

/// How one stated text relates to the published wording of its code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum TextStatus {
    Same,
    Differs,
    /// The published wording has a blank or a choice to fill in.
    HasBlank,
    /// The sources give no text for this code and language.
    NoPublishedText,
    /// The document states a code without a text.
    NoStatedText,
}

#[derive(Debug, Clone, Serialize)]
#[non_exhaustive]
pub struct StatementCheck {
    pub code: String,
    pub status: TextStatus,
    pub stated: Option<String>,
    pub published: Option<&'static str>,
    /// The stated text itself still has something to fill in or choose, even
    /// where it is the same as the published wording.
    pub unfilled: bool,
    /// Anything other than a completed text that matches the published one.
    pub requires_review: bool,
}

/// Every object under `value` that names an H or P statement code.
fn each_statement(value: &mut Value, visit: &mut dyn FnMut(&mut serde_json::Map<String, Value>)) {
    match value {
        Value::Object(map) => {
            if ["HazardStatementCode", "PrecautionaryStatementCode"]
                .iter()
                .any(|key| map.contains_key(*key))
            {
                visit(map);
            }
            for child in map.values_mut() {
                each_statement(child, visit);
            }
        }
        Value::Array(items) => {
            for child in items {
                each_statement(child, visit);
            }
        }
        _ => {}
    }
}

fn code_of(map: &serde_json::Map<String, Value>) -> Option<String> {
    map.get("HazardStatementCode")
        .or_else(|| map.get("PrecautionaryStatementCode"))
        .and_then(Value::as_str)
        .map(str::to_owned)
}

/// The stated text; an array of lines is joined with spaces.
fn stated_of(map: &serde_json::Map<String, Value>) -> Option<String> {
    let text = match map.get("FullText")? {
        Value::String(s) => s.clone(),
        Value::Array(lines) => lines
            .iter()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>()
            .join(" "),
        _ => return None,
    };
    (!text.trim().is_empty()).then_some(text)
}

fn parse(json: &str) -> Result<Value, Error> {
    serde_json::from_str(json).map_err(|e| Error(e.to_string()))
}

/// Compare the text of every statement code with the published wording.
pub fn check_statement_texts(mhlw_json: &str, lang: &str) -> Result<Vec<StatementCheck>, Error> {
    statement("H225", lang)?;
    let mut document = parse(mhlw_json)?;
    let mut checks = Vec::new();
    each_statement(&mut document, &mut |map| {
        let Some(code) = code_of(map) else { return };
        let stated = stated_of(map);
        let published = statement(&code, lang).ok().flatten();
        let status = match (&stated, published) {
            (None, _) => TextStatus::NoStatedText,
            (_, None) => TextStatus::NoPublishedText,
            (Some(a), Some(b)) if same_statement_text(a, b) => TextStatus::Same,
            (_, Some(b)) if has_blank(b) => TextStatus::HasBlank,
            _ => TextStatus::Differs,
        };
        let unfilled = stated.as_deref().is_some_and(has_blank);
        checks.push(StatementCheck {
            unfilled,
            requires_review: status != TextStatus::Same || unfilled,
            code,
            status,
            stated,
            published,
        });
    });
    Ok(checks)
}

/// The document with the published wording as the `FullText` of each statement
/// code, to render it in `lang`. A stated text is kept where the sources give
/// none or leave a blank to fill in. A code without any text gets the published
/// one even then; [`check_statement_texts`] marks it `unfilled`.
pub fn with_published_statements(mhlw_json: &str, lang: &str) -> Result<String, Error> {
    statement("H225", lang)?;
    let mut document = parse(mhlw_json)?;
    each_statement(&mut document, &mut |map| {
        let Some(code) = code_of(map) else { return };
        let Some(text) = statement(&code, lang).ok().flatten() else {
            return;
        };
        if !has_blank(text) || stated_of(map).is_none() {
            map.insert("FullText".into(), text.into());
        }
    });
    serde_json::to_string_pretty(&document).map_err(|e| Error(e.to_string()))
}
