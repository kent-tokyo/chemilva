//! Designated quantities, hazard grades and mixed-loading pairs.
//!
//! - 危険物の規制に関する政令 別表第三 (designated quantities), 第1条の11.
//! - 危険物の規制に関する規則 第39条の2 (hazard grades), 別表第4 (mixed loading).
//!
//! Only numbers and class pairs are reproduced; see [`super::SOURCES`].
use super::{Category, Grade, Unit};

/// Class (1-6), designated quantity and its unit, and hazard grade.
/// `water_soluble` matters only for the class 4 petroleum categories.
pub(crate) fn entry(category: Category, water_soluble: bool) -> (u8, u32, Unit, Grade) {
    use Category::*;
    use Grade::{I, II, III};
    use Unit::{Kg, L};
    match category {
        OxidizingSolidType1 => (1, 50, Kg, I),
        OxidizingSolidType2 => (1, 300, Kg, II),
        OxidizingSolidType3 => (1, 1000, Kg, III),
        PhosphorusSulfides => (2, 100, Kg, II),
        RedPhosphorus => (2, 100, Kg, II),
        Sulfur => (2, 100, Kg, II),
        CombustibleSolidType1 => (2, 100, Kg, II),
        IronPowder => (2, 500, Kg, III),
        CombustibleSolidType2 => (2, 500, Kg, III),
        FlammableSolid => (2, 1000, Kg, III),
        Potassium | Sodium | Alkylaluminium | Alkyllithium => (3, 10, Kg, I),
        PyrophoricWaterReactiveType1 => (3, 10, Kg, I),
        YellowPhosphorus => (3, 20, Kg, I),
        PyrophoricWaterReactiveType2 => (3, 50, Kg, II),
        PyrophoricWaterReactiveType3 => (3, 300, Kg, II),
        SpecialFlammable => (4, 50, L, I),
        Petroleum1 => (4, if water_soluble { 400 } else { 200 }, L, II),
        Alcohols => (4, 400, L, II),
        Petroleum2 => (4, if water_soluble { 2000 } else { 1000 }, L, III),
        Petroleum3 => (4, if water_soluble { 4000 } else { 2000 }, L, III),
        Petroleum4 => (4, 6000, L, III),
        AnimalVegetableOil => (4, 10000, L, III),
        SelfReactiveType1 => (5, 10, Kg, I),
        SelfReactiveType2 => (5, 100, Kg, II),
        OxidizingLiquid => (6, 300, Kg, I),
    }
}

/// 別表第4: classes that may share a vehicle. Goods of one class always may.
pub(crate) fn may_share(a: u8, b: u8) -> bool {
    a == b
        || matches!(
            (a.min(b), a.max(b)),
            (1, 6) | (2, 4) | (2, 5) | (3, 4) | (4, 5)
        )
}
