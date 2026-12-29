use super::{tables, *};
use chemilva_core::Error;
use std::collections::{BTreeMap, BTreeSet};

/// The text the rules were taken from, as published by e-Gov (retrieved
/// 2026-12-29). Later amendments are not reflected.
pub const SOURCES: [&str; 3] = [
    "消防法 323AC1000000186_20261218_508AC0000000098",
    "危険物の規制に関する政令 334CO0000000306_20261221_508CO0000000375",
    "危険物の規制に関する規則 334M50000002055_20260630_508M60000008083",
];

const LIMITS: [&str; 5] = [
    "categories are taken as supplied; the judgement tests of the Act are not performed",
    "goods of the High Pressure Gas Safety Act must not share the vehicle except as notified (規則 第46条); not checked",
    "container material, construction, fill ratio, stacking height, small-container labelling exceptions and local ordinances are not checked",
    "combined packaging of different classes allowed by notification (規則 第43条の3) is not considered",
    "the one-tenth exemption is applied only when all goods of that class together are within it, which is stricter than a per-item reading",
];

/// Exact multiples are sums of `quantity × (DENOMINATOR / designated)`;
/// every designated quantity divides 60000.
const DENOMINATOR: u128 = 60_000;
const ONE: u128 = DENOMINATOR * Amount::SCALE as u128;

fn multiple_text(units: u128) -> String {
    let micro = units / DENOMINATOR;
    let scale = Amount::SCALE as u128;
    let (whole, frac) = (micro / scale, micro % scale);
    if frac == 0 {
        whole.to_string()
    } else {
        format!("{whole}.{}", format!("{frac:06}").trim_end_matches('0'))
    }
}

fn needs(item: &mut ItemReport, flag: Option<bool>, name: &str) -> Option<bool> {
    if flag.is_none() {
        item.missing.insert(name.into());
    }
    flag
}

fn marks(r: &mut ItemReport, item: &Item, category: Category) {
    let class = r.class.unwrap_or_default();
    let mut cautions: Vec<&str> = Vec::new();
    let mut coverings: Vec<&str> = Vec::new();
    const LIGHT: &str = "light-shielding (遮光性)";
    const WATER: &str = "waterproof (防水性)";
    match class {
        1 => {
            cautions.extend(["火気・衝撃注意", "可燃物接触注意"]);
            coverings.push(LIGHT);
            if needs(r, item.alkali_metal_peroxide, "alkali_metal_peroxide") == Some(true) {
                cautions.push("禁水");
                coverings.push(WATER);
            }
        }
        2 => {
            let metal = match category {
                Category::IronPowder => Some(true),
                Category::CombustibleSolidType1 | Category::CombustibleSolidType2 => needs(
                    r,
                    item.metal_powder_or_magnesium,
                    "metal_powder_or_magnesium",
                ),
                _ => Some(false),
            };
            if category == Category::FlammableSolid {
                cautions.push("火気厳禁");
            } else if metal == Some(true) {
                cautions.extend(["火気注意", "禁水"]);
                coverings.push(WATER);
            } else if metal == Some(false) {
                cautions.push("火気注意");
            }
        }
        3 => {
            let pyrophoric = needs(r, item.pyrophoric, "pyrophoric");
            let water = needs(r, item.water_reactive, "water_reactive");
            if pyrophoric == Some(true) {
                cautions.extend(["空気接触厳禁", "火気厳禁"]);
                coverings.push(LIGHT);
            }
            if water == Some(true) {
                cautions.push("禁水");
                coverings.push(WATER);
            }
        }
        4 => {
            cautions.push("火気厳禁");
            if category == Category::SpecialFlammable {
                coverings.push(LIGHT);
            }
            if matches!(
                category,
                Category::Petroleum1 | Category::Petroleum2 | Category::Petroleum3
            ) && item.water_soluble == Some(true)
            {
                cautions.push("水溶性");
            }
        }
        5 => {
            cautions.extend(["火気厳禁", "衝撃注意"]);
            coverings.push(LIGHT);
            r.missing
                .insert("whether it decomposes at 55 °C or less (temperature control)".into());
        }
        _ => {
            cautions.push("可燃物接触注意");
            coverings.push(LIGHT);
        }
    }
    r.cautions = cautions.into_iter().map(String::from).collect();
    r.coverings = coverings.into_iter().map(String::from).collect();
}

/// The class, multiple and marks of one item, and its exact multiple when the
/// category is stated.
fn check_item(item: &Item) -> Result<(ItemReport, Option<u128>), Error> {
    let mut r = ItemReport {
        id: item.id.clone(),
        category: item.category,
        class: None,
        grade: None,
        designated_quantity: None,
        multiple: None,
        cautions: BTreeSet::new(),
        coverings: BTreeSet::new(),
        missing: BTreeSet::new(),
        candidates: None,
    };
    let Some(category) = item.category else {
        r.missing.insert("category".into());
        r.candidates = item.liquid.as_ref().map(class4_candidates);
        return Ok((r, None));
    };
    let soluble_matters = matches!(
        category,
        Category::Petroleum1 | Category::Petroleum2 | Category::Petroleum3
    );
    let soluble = if soluble_matters {
        needs(&mut r, item.water_soluble, "water_soluble")
    } else {
        None
    };
    // An unstated solubility takes the smaller (non-soluble) quantity, so the
    // multiple is not understated.
    let (class, designated, unit, grade) = tables::entry(category, soluble == Some(true));
    if item.unit != unit {
        return Err(Error(format!(
            "item {}: this category is measured in {}",
            item.id,
            if unit == Unit::L { "l" } else { "kg" }
        )));
    }
    let multiple = u128::from(item.quantity.micros()) * (DENOMINATOR / u128::from(designated));
    r.class = Some(class);
    r.grade = Some(grade);
    r.designated_quantity = Some(designated);
    r.multiple = Some(multiple_text(multiple));
    marks(&mut r, item, category);
    Ok((r, Some(multiple)))
}

/// Whether each pair of items of different classes may share the vehicle.
fn mixed_loading(items: &[ItemReport], by_class: &BTreeMap<u8, u128>, complete: bool) -> Vec<Pair> {
    let mut mixed_loading = Vec::new();
    for (i, a) in items.iter().enumerate() {
        for b in &items[i + 1..] {
            let sharing = match (a.class, b.class) {
                (Some(x), Some(y)) if x == y => continue,
                (Some(x), Some(y)) if tables::may_share(x, y) => Sharing::Allowed,
                (Some(x), Some(y)) => {
                    let small = |c: u8| by_class.get(&c).is_some_and(|&m| m <= ONE / 10);
                    // An uncategorised item could raise its class above one tenth.
                    if (small(x) || small(y)) && complete {
                        Sharing::ExemptSmallQuantity
                    } else if small(x) || small(y) {
                        Sharing::Undetermined
                    } else {
                        Sharing::Prohibited
                    }
                }
                _ => Sharing::Undetermined,
            };
            mixed_loading.push(Pair {
                first: a.id.clone(),
                second: b.id.clone(),
                sharing,
            });
        }
    }
    mixed_loading
}

/// Check one load. Errors are invalid input only; missing facts are reported.
pub fn check(load: &Load) -> Result<Report, Error> {
    if load.id.trim().is_empty() || load.items.is_empty() {
        return Err(Error("a load needs an id and at least one item".into()));
    }
    if load.items.len() > 1000 {
        return Err(Error("a load is limited to 1000 items".into()));
    }
    let mut seen = BTreeSet::new();
    let mut items = Vec::new();
    // Exact multiple of each categorised item, and of each class.
    let mut units: Vec<Option<u128>> = Vec::new();
    let mut by_class: BTreeMap<u8, u128> = BTreeMap::new();
    for item in &load.items {
        if item.id.trim().is_empty() || !seen.insert(item.id.as_str()) {
            return Err(Error("item ids must be nonempty and unique".into()));
        }
        let (report, multiple) = check_item(item)?;
        if let (Some(class), Some(multiple)) = (report.class, multiple) {
            *by_class.entry(class).or_default() += multiple;
        }
        units.push(multiple);
        items.push(report);
    }
    let total: u128 = units.iter().flatten().sum();
    let complete = units.iter().all(Option::is_some);
    // Where water solubility is unstated, the multiple is an upper bound and
    // half of it the lower bound.
    let lower: u128 = items
        .iter()
        .zip(&units)
        .filter_map(|(r, u)| {
            u.map(|u| {
                if r.missing.contains("water_soluble") {
                    u / 2
                } else {
                    u
                }
            })
        })
        .sum();
    let measures = if lower >= ONE {
        Applies::Required
    } else if complete && total < ONE {
        Applies::NotRequired
    } else {
        Applies::Undetermined
    };
    let mixed_loading = mixed_loading(&items, &by_class, complete);
    Ok(Report {
        load_id: load.id.clone(),
        items,
        total_multiple: multiple_text(total),
        complete,
        designated_quantity_measures: measures,
        mixed_loading,
        limitations: LIMITS.iter().map(|s| (*s).into()).collect(),
        sources: SOURCES.iter().map(|s| (*s).into()).collect(),
    })
}

/// [`check`] with JSON in and out.
pub fn check_json(load_json: &str) -> Result<String, Error> {
    let load: Load = serde_json::from_str(load_json).map_err(|e| Error(e.to_string()))?;
    serde_json::to_string(&check(&load)?).map_err(|e| Error(e.to_string()))
}
