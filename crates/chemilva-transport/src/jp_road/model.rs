use super::{Amount, Candidates, LiquidProperties};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// 品名 and 性質 of 政令 別表第三. Which one applies is decided by the tests of the
/// Act, not by this crate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum Category {
    OxidizingSolidType1,
    OxidizingSolidType2,
    OxidizingSolidType3,
    PhosphorusSulfides,
    RedPhosphorus,
    Sulfur,
    CombustibleSolidType1,
    IronPowder,
    CombustibleSolidType2,
    FlammableSolid,
    Potassium,
    Sodium,
    Alkylaluminium,
    Alkyllithium,
    YellowPhosphorus,
    PyrophoricWaterReactiveType1,
    PyrophoricWaterReactiveType2,
    PyrophoricWaterReactiveType3,
    SpecialFlammable,
    Petroleum1,
    Alcohols,
    Petroleum2,
    Petroleum3,
    Petroleum4,
    AnimalVegetableOil,
    SelfReactiveType1,
    SelfReactiveType2,
    OxidizingLiquid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Unit {
    Kg,
    L,
}

/// 危険等級.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Grade {
    I,
    II,
    III,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Item {
    pub id: String,
    /// Absent when the goods have not been categorised.
    #[serde(default)]
    pub category: Option<Category>,
    pub quantity: Amount,
    pub unit: Unit,
    /// Class 4 petroleum categories only (政令 別表第三 備考 9, 10).
    #[serde(default)]
    pub water_soluble: Option<bool>,
    /// Class 1: an alkali metal peroxide or containing one.
    #[serde(default)]
    pub alkali_metal_peroxide: Option<bool>,
    /// Class 2: iron powder, metal powder or magnesium, or containing one.
    #[serde(default)]
    pub metal_powder_or_magnesium: Option<bool>,
    /// Class 3: 自然発火性物品.
    #[serde(default)]
    pub pyrophoric: Option<bool>,
    /// Class 3: 禁水性物品.
    #[serde(default)]
    pub water_reactive: Option<bool>,
    /// Test values used only to suggest a class 4 category when it is absent.
    #[serde(default)]
    pub liquid: Option<LiquidProperties>,
}

/// Goods carried on one vehicle.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Load {
    pub id: String,
    pub items: Vec<Item>,
}

/// Whether a measure that starts at one designated quantity applies.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Applies {
    Required,
    NotRequired,
    Undetermined,
}

#[derive(Debug, Clone, Serialize)]
pub struct ItemReport {
    pub id: String,
    pub category: Option<Category>,
    /// 類 (1-6).
    pub class: Option<u8>,
    pub grade: Option<Grade>,
    pub designated_quantity: Option<u32>,
    /// Quantity divided by the designated quantity, truncated to six decimals.
    pub multiple: Option<String>,
    /// 注意事項 to show on the container (規則 第44条).
    pub cautions: BTreeSet<String>,
    /// Coverings during carriage (規則 第45条).
    pub coverings: BTreeSet<String>,
    /// Facts needed to complete this item.
    pub missing: BTreeSet<String>,
    pub candidates: Option<Candidates>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Sharing {
    Allowed,
    Prohibited,
    /// The table is not applied to goods of one tenth of the designated
    /// quantity or less.
    ExemptSmallQuantity,
    Undetermined,
}

#[derive(Debug, Clone, Serialize)]
pub struct Pair {
    pub first: String,
    pub second: String,
    pub sharing: Sharing,
}

#[derive(Debug, Clone, Serialize)]
pub struct Report {
    pub load_id: String,
    pub items: Vec<ItemReport>,
    /// Sum of the multiples of the categorised items, truncated to six
    /// decimals. A lower bound if `complete` is false.
    pub total_multiple: String,
    pub complete: bool,
    /// Vehicle sign 「危」, fire extinguisher and care when stopping: required
    /// from one designated quantity (政令 第30条).
    pub designated_quantity_measures: Applies,
    /// Pairs of items whose classes differ.
    pub mixed_loading: Vec<Pair>,
    pub limitations: BTreeSet<String>,
    pub sources: Vec<String>,
}
