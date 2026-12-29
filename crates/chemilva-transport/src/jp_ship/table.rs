use crate::us49::SourceInfo;
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

/// One row of 別表第一. Text and codes are as published; an empty value is a
/// `-` in the notice.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    /// `UN1090`.
    pub number: String,
    pub name_ja: String,
    pub name_en: String,
    /// Superscripts on the Japanese name: `P` and `*`.
    pub markers: Vec<String>,
    /// 分類.
    pub category: String,
    /// 項目.
    pub subcategory: String,
    /// 等級. `x` means carriage needs the permission of the district transport
    /// bureau.
    pub class: String,
    /// 隔離区分 of explosives.
    pub compatibility_group: String,
    /// 副次危険性等級.
    pub subsidiary: Vec<String>,
    /// `I`, `II`, `III` or empty.
    pub packing_group: String,
    pub limited_quantity: String,
    pub excepted_quantity: String,
    pub packaging: Vec<String>,
    pub packaging_provisions: Vec<String>,
    pub large_packaging: Vec<String>,
    pub large_packaging_provisions: Vec<String>,
    pub ibc: Vec<String>,
    pub ibc_provisions: Vec<String>,
    pub portable_tank: Vec<String>,
    pub portable_tank_provisions: Vec<String>,
    pub flexible_bulk_container: Vec<String>,
    pub special_provisions: Vec<String>,
    /// 積載方法.
    pub stowage: Vec<String>,
    /// 隔離.
    pub segregation: Vec<String>,
    /// 備考.
    pub remarks: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShipTable {
    pub source: SourceInfo,
    pub entries: Vec<Entry>,
}

static TABLE: LazyLock<ShipTable> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../data/jp-ship.json")).expect("bundled table is valid")
});

/// The bundled table.
pub fn ship_table() -> &'static ShipTable {
    &TABLE
}

/// Every row with this UN number (`1090` or `UN1090`). An empty result means
/// the number is not in this list, not that the goods are unregulated.
pub fn lookup(number: &str) -> Vec<&'static Entry> {
    let number = crate::us49::normalize(number);
    TABLE
        .entries
        .iter()
        .filter(|e| !number.is_empty() && e.number == number)
        .collect()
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
