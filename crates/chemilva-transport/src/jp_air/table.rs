use crate::{Edition, rows::Rows, us49::SourceInfo};
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

/// A packing instruction and the most one package may hold. `積載禁止` as the
/// instruction means carriage is forbidden; empty means none is listed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Allowance {
    pub instruction: String,
    pub quantity: String,
}

/// What the list says for one packing group.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PackingOption {
    /// `I`, `II`, `III` or empty.
    pub packing_group: String,
    pub excepted_quantity: String,
    /// Limited quantity (少量輸送許容物件).
    pub limited: Allowance,
    /// Passenger aircraft.
    pub passenger: Allowance,
    /// Cargo aircraft only.
    pub cargo: Allowance,
}

/// One row of 別表第一. Text and codes are as published.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    /// `UN1090`; empty when the list gives no number.
    pub number: String,
    pub name_ja: String,
    pub name_en: String,
    /// `*` on the English name.
    pub markers: Vec<String>,
    /// 分類又は区分.
    pub class: String,
    /// 隔離区分 of explosives.
    pub compatibility_group: String,
    /// 副次危険性. `*` is as published.
    pub subsidiary: Vec<String>,
    /// ラベル.
    pub labels: Vec<String>,
    pub options: Vec<PackingOption>,
    pub special_provisions: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AirTable {
    pub source: SourceInfo,
    pub entries: Vec<Entry>,
}

static TABLE: LazyLock<AirTable> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../data/jp-air.json")).expect("bundled table is valid")
});

static EDITION: LazyLock<Edition> = LazyLock::new(|| Edition::new("2027-01-01", None));

/// The days on which the bundled edition applies.
pub fn edition() -> &'static Edition {
    &EDITION
}

static ROWS: LazyLock<Rows<Entry>> =
    LazyLock::new(|| Rows::new(include_str!("../../data/jp-air.json")));

/// The bundled table.
pub fn air_table() -> &'static AirTable {
    &TABLE
}

/// Where the bundled table came from, without reading its rows.
pub(super) fn source() -> &'static SourceInfo {
    &ROWS.source
}

/// Every row with this UN number (`1090` or `UN1090`). An empty result means
/// the number is not in this list, not that the goods may be carried.
pub fn lookup(number: &str) -> Vec<&'static Entry> {
    ROWS.lookup(&crate::us49::normalize(number))
}

/// Rows whose Japanese or English name contains `text`, ignoring ASCII case.
pub fn search(text: &str) -> Vec<&'static Entry> {
    let needle = text.trim().to_ascii_lowercase();
    TABLE
        .entries
        .iter()
        .filter(|e| {
            !needle.is_empty()
                && (e.name_ja.to_ascii_lowercase().contains(&needle)
                    || e.name_en.to_ascii_lowercase().contains(&needle))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_read_alone_are_the_rows_of_the_table() {
        let whole = air_table();
        assert_eq!(source(), &whole.source);
        assert_eq!(ROWS.rows.len(), whole.entries.len());
        for (row, entry) in ROWS.rows.iter().zip(&whole.entries) {
            assert_eq!(row.number, entry.number);
            assert_eq!(row.get(), entry);
        }
    }
}
