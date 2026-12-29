//! Which packages may share a highway vehicle (177.848).
use super::{PackingGroup, lookup, tables};
use chemilva_core::Error;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Zone {
    A,
    B,
    C,
    D,
}

/// Goods to load. Give an identification number, or the classes of the labels.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Package {
    pub id: String,
    #[serde(default)]
    pub number: Option<String>,
    /// Primary and subsidiary classes; overrides the table's labels.
    #[serde(default)]
    pub hazards: Vec<String>,
    #[serde(default)]
    pub packing_group: Option<PackingGroup>,
    /// Hazard zone of a gas or liquid poisonous by inhalation.
    #[serde(default)]
    pub zone: Option<Zone>,
    #[serde(default)]
    pub liquid: Option<bool>,
}

/// From the least to the most restrictive.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Rule {
    /// The table states no restriction. Other provisions may still apply.
    NoRestriction,
    /// Both are class 1: the compatibility table of 177.848(f) applies.
    Compatibility,
    /// Load only so separated that leaks cannot mix.
    Separate,
    /// Must not be loaded together.
    Prohibited,
    /// The classes could not be determined.
    Undetermined,
}

#[derive(Debug, Clone, Serialize)]
pub struct PackagePair {
    pub first: String,
    pub second: String,
    pub rule: Rule,
}

#[derive(Debug, Clone, Serialize)]
pub struct Segregation {
    pub pairs: Vec<PackagePair>,
    /// Worst case taken where a fact was missing.
    pub assumptions: BTreeSet<String>,
}

/// The classes on a package: as given, or the labels of its table rows. `None`
/// if the number is unknown, forbidden, or its rows disagree.
pub(crate) fn classes(p: &Package) -> Option<Vec<String>> {
    if !p.hazards.is_empty() {
        return Some(p.hazards.clone());
    }
    let rows: Vec<_> = lookup(p.number.as_deref()?)
        .into_iter()
        .filter(|e| {
            p.packing_group
                .is_none_or(|g| e.packing_group == format!("{g:?}"))
        })
        .collect();
    let first = rows.first()?;
    if rows.iter().any(|e| e.labels != first.labels || e.forbidden) {
        return None;
    }
    if first.labels.is_empty() {
        return Some(vec![first.class.clone()]);
    }
    Some(first.labels.clone())
}

pub(crate) fn check_packages(packages: &[Package]) -> Result<(), Error> {
    if packages.len() < 2 || packages.len() > 200 {
        return Err(Error("segregation needs 2 to 200 packages".into()));
    }
    let mut seen = BTreeSet::new();
    if !packages
        .iter()
        .all(|p| !p.id.trim().is_empty() && seen.insert(p.id.as_str()))
    {
        return Err(Error("package ids must be nonempty and unique".into()));
    }
    Ok(())
}

/// Columns of the segregation table that apply to one package.
fn columns(p: &Package, assumptions: &mut BTreeSet<String>) -> Option<Vec<usize>> {
    let classes = classes(p)?;
    let mut out = Vec::new();
    for class in &classes {
        let mut add = |i| out.push(i);
        match class.as_str() {
            c if c.starts_with("1.1") || c.starts_with("1.2") => add(0),
            c if c.starts_with("1.3") => add(1),
            c if c.starts_with("1.4") => add(2),
            c if c.starts_with("1.5") => add(3),
            c if c.starts_with("1.6") => add(4),
            "2.1" => add(5),
            "2.2" => add(6),
            "2.3" => match p.zone {
                Some(Zone::A) => add(7),
                Some(_) => add(8),
                None => {
                    assumptions.insert(format!("{}: hazard zone unstated, zone A taken", p.id));
                    add(7)
                }
            },
            "3" => add(9),
            "4.1" => add(10),
            "4.2" => add(11),
            "4.3" => add(12),
            "5.1" => add(13),
            "5.2" => add(14),
            "6.1" => {
                // Only liquids of packing group I, zone A have a column.
                let may_be_group_one = p.packing_group.is_none_or(|g| g == PackingGroup::I);
                if may_be_group_one && p.liquid != Some(false) && p.zone == Some(Zone::A) {
                    add(15);
                } else if may_be_group_one && p.liquid != Some(false) && p.zone.is_none() {
                    assumptions.insert(format!(
                        "{}: not stated whether it is a zone A poisonous liquid; taken as one",
                        p.id
                    ));
                    add(15);
                }
            }
            "7" => add(16),
            "8" => {
                if p.liquid != Some(false) {
                    if p.liquid.is_none() {
                        assumptions.insert(format!("{}: taken as a corrosive liquid", p.id));
                    }
                    add(17);
                }
            }
            // No column: the table states no restriction for these.
            "6.2" | "9" | "Comb liq" | "None" | "Empty" => {}
            _ => return None,
        }
    }
    Some(out)
}

/// Check every pair of packages against the table. It does not see the
/// cyanide-with-acid rule of 177.848(c) or reactions within one class.
pub fn segregate(packages: &[Package]) -> Result<Segregation, Error> {
    check_packages(packages)?;
    let table = &tables().segregation;
    let mut assumptions = BTreeSet::new();
    let found: Vec<_> = packages
        .iter()
        .map(|p| columns(p, &mut assumptions))
        .collect();
    let mut pairs = Vec::new();
    for i in 0..packages.len() {
        for j in i + 1..packages.len() {
            let rule = match (&found[i], &found[j]) {
                (Some(a), Some(b)) => a
                    .iter()
                    .flat_map(|&x| b.iter().map(move |&y| (x, y)))
                    .map(|(x, y)| match table.rows[x].values[y].as_str() {
                        "X" => Rule::Prohibited,
                        "O" => Rule::Separate,
                        "*" => Rule::Compatibility,
                        _ => Rule::NoRestriction,
                    })
                    .max()
                    .unwrap_or(Rule::NoRestriction),
                _ => Rule::Undetermined,
            };
            pairs.push(PackagePair {
                first: packages[i].id.clone(),
                second: packages[j].id.clone(),
                rule,
            });
        }
    }
    Ok(Segregation { pairs, assumptions })
}
