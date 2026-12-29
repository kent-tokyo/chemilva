//! Candidate class 4 categories from test values, 消防法 別表第一 備考 11-17 and
//! 危険物の規制に関する規則 第1条の3. Exclusions that depend on composition are
//! returned as conditions to check, not assumed.
use super::Category;
use serde::{Deserialize, Serialize};

/// Measured values of a flammable liquid, in °C at one atmosphere.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct LiquidProperties {
    pub flash_point_c: Option<f64>,
    pub boiling_point_c: Option<f64>,
    pub ignition_point_c: Option<f64>,
}

/// What the values suggest. The category still has to be confirmed.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Candidates {
    pub categories: Vec<Category>,
    /// Facts that decide or exclude a candidate and were not supplied.
    pub conditions: Vec<String>,
}

pub fn class4_candidates(p: &LiquidProperties) -> Candidates {
    use Category::*;
    let mut out = Candidates::default();
    let mut add = |c: Category| out.categories.push(c);
    let special_by_ignition = p.ignition_point_c.is_some_and(|t| t <= 100.0);
    let special_by_volatility =
        p.flash_point_c.is_some_and(|f| f <= -20.0) && p.boiling_point_c.is_some_and(|b| b <= 40.0);
    let mut note: Vec<&str> = Vec::new();
    if special_by_ignition || special_by_volatility {
        add(SpecialFlammable);
    } else {
        match p.flash_point_c {
            None => note.push("flash point is needed to suggest a category"),
            Some(f) if f < 21.0 => {
                add(Petroleum1);
                if f <= -20.0 && p.boiling_point_c.is_none() {
                    add(SpecialFlammable);
                    note.push("boiling point of 40 °C or less would make it a special flammable");
                }
                note.push("saturated monohydric alcohols of one to three carbons are アルコール類");
            }
            Some(f) if f < 70.0 => {
                add(Petroleum2);
                note.push("excluded if combustible content is 40 % or less and flash point is 40 °C or more (see 規則 第1条の3)");
            }
            Some(f) if f < 200.0 => {
                add(Petroleum3);
                note.push(
                    "must be liquid at 20 °C; excluded if combustible content is 40 % or less",
                );
            }
            Some(f) if f < 250.0 => {
                add(Petroleum4);
                note.push(
                    "must be liquid at 20 °C; excluded if combustible content is 40 % or less",
                );
                note.push("animal or vegetable oil extracted from those sources is 動植物油類");
            }
            Some(_) => note
                .push("flash point of 250 °C or more is outside the class 4 petroleum categories"),
        }
        if p.ignition_point_c.is_none() && !out.categories.is_empty() {
            note.push("an ignition point of 100 °C or less would make it a special flammable");
        }
    }
    out.conditions = note.into_iter().map(String::from).collect();
    out
}
