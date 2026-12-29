//! What separation packages need on board a vessel (176.83(b)).
use super::segregation::{check_packages, classes};
use super::{Package, lookup, tables};
use chemilva_core::Error;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

/// From the least to the most restrictive.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum VesselRule {
    /// The general table states none; column 10B codes may still require some.
    NoGeneralRestriction,
    /// Both are explosives: the compatibility table of 176.144 applies.
    Compatibility,
    /// "Away from".
    AwayFrom,
    /// "Separated from".
    SeparatedFrom,
    /// "Separated by a complete compartment or hold from".
    CompartmentFrom,
    /// "Separated longitudinally by an intervening complete compartment or
    /// hold from".
    LongitudinallyFrom,
    /// The classes could not be determined.
    Undetermined,
}

#[derive(Debug, Clone, Serialize)]
pub struct VesselPair {
    pub first: String,
    pub second: String,
    pub rule: VesselRule,
}

#[derive(Debug, Clone, Serialize)]
pub struct VesselSegregation {
    pub pairs: Vec<VesselPair>,
    /// Column 10B codes of each package (176.84), not applied here.
    pub codes: BTreeMap<String, BTreeSet<String>>,
}

/// Rows of the table that apply to one package.
fn columns(p: &Package) -> Option<Vec<usize>> {
    let classes = classes(p)?;
    let organic_peroxide = classes.iter().any(|c| c == "5.2");
    let mut out = Vec::new();
    for (i, class) in classes.iter().enumerate() {
        let column = match class.as_str() {
            // An explosive subsidiary hazard counts as division 1.4, or 1.3
            // for organic peroxides (176.83(a)(6)).
            c if i > 0 && c.starts_with('1') => usize::from(!organic_peroxide) + 1,
            c if c.starts_with("1.1") || c.starts_with("1.2") || c.starts_with("1.5") => 0,
            c if c.starts_with("1.3") => 1,
            c if c.starts_with("1.4") || c.starts_with("1.6") => 2,
            "2.1" => 3,
            "2.2" => 4,
            "2.3" => 5,
            "3" => 6,
            "4.1" => 7,
            "4.2" => 8,
            "4.3" => 9,
            "5.1" => 10,
            "5.2" => 11,
            "6.1" => 12,
            "6.2" => 13,
            "7" => 14,
            "8" => 15,
            "9" => 16,
            "Comb liq" | "None" | "Empty" => continue,
            _ => return None,
        };
        out.push(column);
    }
    Some(out)
}

fn codes(p: &Package) -> BTreeSet<String> {
    p.number
        .as_deref()
        .map(lookup)
        .unwrap_or_default()
        .into_iter()
        .filter(|e| {
            p.packing_group
                .is_none_or(|g| e.packing_group == format!("{g:?}"))
        })
        .flat_map(|e| e.stowage_other.iter().cloned())
        .collect()
}

/// Check every pair of packages against the general table.
pub fn segregate_vessel(packages: &[Package]) -> Result<VesselSegregation, Error> {
    check_packages(packages)?;
    let table = &tables().vessel_segregation;
    let found: Vec<_> = packages.iter().map(columns).collect();
    let mut pairs = Vec::new();
    for i in 0..packages.len() {
        for j in i + 1..packages.len() {
            let rule = match (&found[i], &found[j]) {
                (Some(a), Some(b)) => a
                    .iter()
                    .flat_map(|&x| b.iter().map(move |&y| (x, y)))
                    .map(|(x, y)| match table.rows[x].values[y].as_str() {
                        "1" => VesselRule::AwayFrom,
                        "2" => VesselRule::SeparatedFrom,
                        "3" => VesselRule::CompartmentFrom,
                        "4" => VesselRule::LongitudinallyFrom,
                        "(*)" => VesselRule::Compatibility,
                        _ => VesselRule::NoGeneralRestriction,
                    })
                    .max()
                    .unwrap_or(VesselRule::NoGeneralRestriction),
                _ => VesselRule::Undetermined,
            };
            pairs.push(VesselPair {
                first: packages[i].id.clone(),
                second: packages[j].id.clone(),
                rule,
            });
        }
    }
    Ok(VesselSegregation {
        pairs,
        codes: packages.iter().map(|p| (p.id.clone(), codes(p))).collect(),
    })
}
