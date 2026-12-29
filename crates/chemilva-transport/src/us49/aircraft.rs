//! Which packages may be stowed next to each other on an aircraft (175.78).
use super::segregation::{check_packages, classes};
use super::{Package, lookup, tables};
use chemilva_core::Error;
use serde::Serialize;
use std::collections::BTreeSet;

/// From the least to the most restrictive.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AircraftRule {
    /// The table states no restriction. Other provisions may still apply.
    NoRestriction,
    /// Both are explosives: Note 1 on compatibility groups applies.
    Compatibility,
    /// Not next to or in contact with each other.
    KeepApart,
    /// Must not be stowed together.
    Prohibited,
    /// The classes could not be determined.
    Undetermined,
}

#[derive(Debug, Clone, Serialize)]
pub struct AircraftPair {
    pub first: String,
    pub second: String,
    pub rule: AircraftRule,
}

#[derive(Debug, Clone, Serialize)]
pub struct AircraftSegregation {
    pub pairs: Vec<AircraftPair>,
    /// Worst case taken where a fact was missing.
    pub assumptions: BTreeSet<String>,
}

struct Load {
    columns: Vec<usize>,
    /// Division 1.4, compatibility group S only, among its explosives.
    only_14s: bool,
    number: String,
}

fn load(p: &Package, assumptions: &mut BTreeSet<String>) -> Option<Load> {
    let classes = classes(p)?;
    let number = p
        .number
        .as_deref()
        .and_then(|n| lookup(n).first().map(|e| e.number.clone()))
        .unwrap_or_default();
    let mut columns = Vec::new();
    for class in &classes {
        let column = match class.as_str() {
            c if c.starts_with('1') => 0,
            "2.1" => 1,
            "2.2" | "2.3" => 2,
            "3" => 3,
            "4.1" => 4,
            "4.2" => 5,
            "4.3" => 6,
            "5.1" => 7,
            "5.2" => 8,
            "8" => 9,
            // The class 9 row is about lithium batteries (175.78(b)(2)).
            "9" if number == "UN3090" || number == "UN3480" => {
                assumptions.insert(format!(
                    "{}: taken as prepared under 173.185(b)(3) or (c)(4)(vi)",
                    p.id
                ));
                10
            }
            // Not in the table: no segregation requirement (175.78(c)(1)).
            "6.1" | "6.2" | "7" | "9" | "Comb liq" | "None" | "Empty" => continue,
            _ => return None,
        };
        columns.push(column);
    }
    let explosives = || classes.iter().filter(|c| c.starts_with('1'));
    Some(Load {
        only_14s: explosives().all(|c| c == "1.4S"),
        columns,
        number,
    })
}

fn rule(a: &Load, b: &Load) -> AircraftRule {
    let table = &tables().aircraft_segregation;
    a.columns
        .iter()
        .flat_map(|&x| b.columns.iter().map(move |&y| (x, y)))
        .map(|(x, y)| match table.rows[x].values[y].as_str() {
            "Note 1" => AircraftRule::Compatibility,
            // Only explosives of 1.4S may be stowed with that class.
            "Note 2" => {
                let explosive = if x == 0 { a } else { b };
                if explosive.only_14s {
                    AircraftRule::NoRestriction
                } else {
                    AircraftRule::Prohibited
                }
            }
            // Engines and machinery need not be kept from division 5.1.
            "X (Note 3)" if a.number == "UN3528" || b.number == "UN3528" => {
                AircraftRule::NoRestriction
            }
            v if v.starts_with('X') => AircraftRule::KeepApart,
            _ => AircraftRule::NoRestriction,
        })
        .max()
        .unwrap_or(AircraftRule::NoRestriction)
}

/// Check every pair of packages against the table. Packages of the same UN
/// number need not be kept apart (175.78(c)(6)).
pub fn segregate_aircraft(packages: &[Package]) -> Result<AircraftSegregation, Error> {
    check_packages(packages)?;
    let mut assumptions = BTreeSet::new();
    let found: Vec<_> = packages.iter().map(|p| load(p, &mut assumptions)).collect();
    let mut pairs = Vec::new();
    for i in 0..packages.len() {
        for j in i + 1..packages.len() {
            let rule = match (&found[i], &found[j]) {
                (Some(a), Some(b)) => {
                    let rule = rule(a, b);
                    let same = !a.number.is_empty() && a.number == b.number;
                    if same && rule == AircraftRule::KeepApart {
                        AircraftRule::NoRestriction
                    } else {
                        rule
                    }
                }
                _ => AircraftRule::Undetermined,
            };
            pairs.push(AircraftPair {
                first: packages[i].id.clone(),
                second: packages[j].id.clone(),
                rule,
            });
        }
    }
    Ok(AircraftSegregation { pairs, assumptions })
}
