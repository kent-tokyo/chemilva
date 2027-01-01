use crate::rows::Rows;
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

/// One row of the Hazardous Materials Table. Text is as published.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    /// `UN1090`, `NA1993` (US only) or `ID8000`; empty when forbidden.
    pub number: String,
    pub name: String,
    /// Hazard class or division; empty when forbidden.
    pub class: String,
    pub forbidden: bool,
    /// Column 1: `+`, `A`, `D`, `G`, `I`, `W`.
    pub symbols: String,
    pub packing_group: String,
    /// Label codes: primary first, then subsidiary.
    pub labels: Vec<String>,
    pub special_provisions: Vec<String>,
    pub exceptions: String,
    pub non_bulk_packaging: String,
    pub bulk_packaging: String,
    pub passenger_quantity: String,
    pub cargo_quantity: String,
    pub stowage_location: String,
    pub stowage_other: Vec<String>,
}

/// Where a bundled table came from.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourceInfo {
    pub title: String,
    pub publisher: String,
    pub url: String,
    pub amended_as_of: String,
    /// SHA-256 of the source XML.
    pub sha256: String,
    pub note: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HazmatTable {
    pub source: SourceInfo,
    pub entries: Vec<Entry>,
}

static TABLE: LazyLock<HazmatTable> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../data/us-hmt.json")).expect("bundled table is valid")
});

static ROWS: LazyLock<Rows<Entry>> =
    LazyLock::new(|| Rows::new(include_str!("../../data/us-hmt.json")));

/// The bundled table.
pub fn hazmat_table() -> &'static HazmatTable {
    &TABLE
}

/// Where the bundled table came from, without reading its rows.
pub fn hazmat_source() -> &'static SourceInfo {
    &ROWS.source
}

/// `1090` and `un 1090` mean `UN1090`.
pub(crate) fn normalize(number: &str) -> String {
    let compact: String = number
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect::<String>()
        .to_ascii_uppercase();
    if compact.len() == 4 && compact.bytes().all(|b| b.is_ascii_digit()) {
        format!("UN{compact}")
    } else {
        compact
    }
}

/// Every row with this identification number. An empty result means the number
/// is not in this table, not that the goods are unregulated.
pub fn lookup(number: &str) -> Vec<&'static Entry> {
    ROWS.lookup(&normalize(number))
}

/// Rows whose name contains `text`, ignoring ASCII case.
pub fn search(text: &str) -> Vec<&'static Entry> {
    let needle = text.trim().to_ascii_lowercase();
    TABLE
        .entries
        .iter()
        .filter(|e| !needle.is_empty() && e.name.to_ascii_lowercase().contains(&needle))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_read_alone_are_the_rows_of_the_table() {
        let whole = hazmat_table();
        assert_eq!(hazmat_source(), &whole.source);
        assert_eq!(ROWS.rows.len(), whole.entries.len());
        for (row, entry) in ROWS.rows.iter().zip(&whole.entries) {
            assert_eq!(row.number, entry.number);
            assert_eq!(row.get(), entry);
        }
    }
}
