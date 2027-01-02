//! A bundled table whose rows are read when they are first asked for. A lookup
//! by number answers with a handful of some thousands of rows, so reading them
//! all would cost far more than the lookup.

use crate::us49::SourceInfo;
use serde::{Deserialize, de::DeserializeOwned};
use std::sync::OnceLock;

/// Splits a bundled file into its JSON without the rows, and the rows. The
/// generators write one row to a line, last in the file, which a test checks for
/// every table.
pub(crate) fn split(json: &'static str) -> (String, impl Iterator<Item = &'static str>) {
    let (head, body) = json
        .split_once("\"entries\":[\n")
        .expect("bundled table has rows");
    let body = body
        .trim_end()
        .strip_suffix("]}")
        .expect("bundled table ends with its rows");
    let rows = body.lines().map(|line| line.trim_end_matches(','));
    (format!("{head}\"entries\":[]}}"), rows)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Header {
    source: SourceInfo,
    #[serde(rename = "entries")]
    _entries: [(); 0],
}

/// One row, not yet read.
pub(crate) struct Row<T> {
    pub number: &'static str,
    text: &'static str,
    read: OnceLock<T>,
}

impl<T: DeserializeOwned> Row<T> {
    pub(crate) fn new(text: &'static str) -> Self {
        // The generators write the number first, as a string without escapes,
        // which a test checks for every row.
        let number = text
            .strip_prefix("{\"number\":\"")
            .and_then(|rest| rest.split_once('"'))
            .expect("bundled rows start with their number")
            .0;
        Self {
            number,
            text,
            read: OnceLock::new(),
        }
    }

    pub(crate) fn get(&self) -> &T {
        self.read
            .get_or_init(|| serde_json::from_str(self.text).expect("bundled row is valid"))
    }
}

/// A table as its header and unread rows.
pub(crate) struct Rows<T> {
    pub source: SourceInfo,
    pub rows: Vec<Row<T>>,
}

impl<T: DeserializeOwned> Rows<T> {
    pub(crate) fn new(json: &'static str) -> Self {
        let (header, rows) = split(json);
        let header: Header = serde_json::from_str(&header).expect("bundled table is valid");
        Self {
            source: header.source,
            rows: rows.map(Row::new).collect(),
        }
    }

    /// Every row with this number; none for an empty one.
    pub(crate) fn lookup(&self, number: &str) -> Vec<&T> {
        self.rows
            .iter()
            .filter(|r| !number.is_empty() && r.number == number)
            .map(Row::get)
            .collect()
    }
}
