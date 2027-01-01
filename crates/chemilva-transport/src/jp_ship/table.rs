use crate::{Edition, us49::SourceInfo};
use chemilva_core::{Date, Error};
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

/// The rows the amendment in force from 2027-01-01 replaces.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Amendment {
    source: SourceInfo,
    /// UN numbers whose rows are replaced by those in `entries`; one without a
    /// row is deleted.
    replaced: Vec<String>,
    entries: Vec<Entry>,
}

static BEFORE_2027: LazyLock<ShipTable> = LazyLock::new(published);

/// The table as published before the amendment.
fn published() -> ShipTable {
    serde_json::from_str(include_str!("../../data/jp-ship.json")).expect("bundled table is valid")
}

static FROM_2027: LazyLock<ShipTable> = LazyLock::new(|| {
    let amendment: Amendment = serde_json::from_str(include_str!("../../data/jp-ship-2027.json"))
        .expect("bundled amendment is valid");
    // Read afresh rather than copied from `BEFORE_2027`: asking about today
    // needs this table only, and reading one costs less than reading and
    // copying it.
    let mut entries = published().entries;
    entries.retain(|e| !amendment.replaced.contains(&e.number));
    entries.extend(amendment.entries);
    entries.sort_by(|a, b| a.number.cmp(&b.number));
    ShipTable {
        source: amendment.source,
        entries,
    }
});

static EDITIONS: LazyLock<[Edition; 2]> = LazyLock::new(|| {
    [
        Edition::new("2025-01-01", Some("2026-12-31")),
        Edition::new("2027-01-01", None),
    ]
});

/// The newest bundled table, in force from 2027-01-01.
pub fn ship_table() -> &'static ShipTable {
    &FROM_2027
}

/// The table that applies on `as_of`, or the newest one when no date is given,
/// with the days it applies on. A date before the earliest bundled edition is
/// an error.
pub fn ship_table_on(
    as_of: Option<&Date>,
) -> Result<(&'static ShipTable, &'static Edition), Error> {
    let [old, new] = &*EDITIONS;
    match as_of {
        Some(date) if old.applies_on(date) => Ok((&BEFORE_2027, old)),
        Some(date) => {
            new.require(date).map_err(|_| {
                Error(format!(
                    "no bundled edition applies on {date}: the lists cover {} onwards",
                    old.effective_from
                ))
            })?;
            Ok((&FROM_2027, new))
        }
        None => Ok((&FROM_2027, new)),
    }
}

/// Every row with this UN number (`1090` or `UN1090`) in the newest table. An
/// empty result means the number is not in this list, not that the goods are
/// unregulated.
pub fn lookup(number: &str) -> Vec<&'static Entry> {
    lookup_in(ship_table(), number)
}

pub(super) fn lookup_in(table: &'static ShipTable, number: &str) -> Vec<&'static Entry> {
    let number = crate::us49::normalize(number);
    table
        .entries
        .iter()
        .filter(|e| !number.is_empty() && e.number == number)
        .collect()
}

/// Rows of the newest table whose Japanese or English name contains `text`,
/// ignoring ASCII case.
pub fn search(text: &str) -> Vec<&'static Entry> {
    search_in(ship_table(), text)
}

pub(super) fn search_in(table: &'static ShipTable, text: &str) -> Vec<&'static Entry> {
    let needle = text.trim().to_ascii_lowercase();
    table
        .entries
        .iter()
        .filter(|e| {
            !needle.is_empty()
                && (e.name_ja.to_ascii_lowercase().contains(&needle)
                    || e.name_en.to_ascii_lowercase().contains(&needle))
        })
        .collect()
}
