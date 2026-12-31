//! Annual handled amount per substance under Japan's PRTR/SDS law (化管法),
//! from issued quantities and product formulations.
//!
//! This is the amount that was issued, split into listed substances. It is not
//! an estimate of releases, not the law's full handled amount (which also counts
//! manufacture and other use), and it does not decide whether a report is due.
//! Nothing that was not supplied is assumed: an unknown quantity, density,
//! conversion factor or part of a formulation is reported as missing.
use crate::{
    Catalog, Category, Date, Designation, Error, Identifier, Source,
    check::require,
    composition::{Component, Composition, Expansion, Item},
    mixture::{self, Basis, Evidence, Interval, Percent, RuleSet},
};
use chematic_resolver::is_valid_cas;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

/// Base units (kg, L and kg/L) carry nine decimal places.
const SCALE: u128 = 1_000_000_000;
/// Largest accepted quantity in kg or L.
const MAX_QUANTITY: u128 = 1_000_000_000_000;
/// Largest accepted density in kg/L.
const MAX_DENSITY: u128 = 100;
/// Largest number of issue records in one request.
pub const MAX_ISSUES: usize = 100_000;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    /// Japanese fiscal year: 2026 is April 2026 to March 2027.
    pub fiscal_year: u16,
    pub issues: Vec<Issue>,
    /// Formulations, as for [`Composition`].
    pub items: Vec<Item>,
    #[serde(default)]
    pub sources: BTreeMap<String, Source>,
    /// Factors for designations counted as an element or without water.
    #[serde(default)]
    pub conversions: Vec<Conversion>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Issue {
    pub item: String,
    pub quantity: Quantity,
    /// Needed when the quantity is a volume.
    #[serde(default)]
    pub density: Option<Density>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Quantity {
    pub value: String,
    pub unit: Unit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Unit {
    #[serde(rename = "kg")]
    Kilogram,
    #[serde(rename = "g")]
    Gram,
    #[serde(rename = "t")]
    Tonne,
    #[serde(rename = "L")]
    Litre,
    #[serde(rename = "mL")]
    Millilitre,
    #[serde(rename = "m3")]
    CubicMetre,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Density {
    pub min: String,
    pub max: String,
    pub unit: DensityUnit,
    pub references: Vec<Evidence>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DensityUnit {
    #[serde(rename = "kg/L")]
    KilogramPerLitre,
}

/// `numerator / denominator` of the substance's mass is counted.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Conversion {
    pub cas: String,
    /// The element named by the designation's note (for example `鉛`), or
    /// `anhydrous` when water of hydration is left out.
    pub basis: String,
    pub numerator: u64,
    pub denominator: u64,
    pub references: Vec<Evidence>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Assessed,
    NeedsInformation,
    /// Class II substances are not part of the handled amount.
    NotReportable,
}

#[derive(Debug, Clone, Serialize)]
pub struct Range {
    pub min: String,
    /// `None` when no upper limit follows from what was supplied.
    pub max: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Row {
    pub cas: String,
    pub designation: Designation,
    pub status: Status,
    pub reasons: Vec<&'static str>,
    pub handled_kg: Option<Range>,
    /// Content from which an item counts, applied to the sum of all substances
    /// under the same ordinance number.
    pub threshold_percent: Percent,
    pub below_threshold_items: Vec<String>,
    /// The content range straddles the threshold: counted in `max` only.
    pub undecided_items: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Warning {
    pub kind: &'static str,
    /// An issued item that contains another issued item.
    pub item: String,
    pub contains: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Report {
    pub fiscal_year: u16,
    pub status: Status,
    pub snapshot_id: String,
    pub reasons: Vec<&'static str>,
    pub substances: Vec<Row>,
    /// Issued items with a part whose substances are not known. Any listed
    /// substance may also be in it.
    pub unknown_items: Vec<String>,
    pub not_in_source_list: Vec<String>,
    pub warnings: Vec<Warning>,
    pub limitations: Vec<&'static str>,
    pub sources: Vec<Source>,
}

const LIMITATIONS: [&str; 3] = [
    "issued_quantity_is_not_the_whole_statutory_handled_amount",
    "excluded_products_not_evaluated",
    "reporting_obligation_not_evaluated",
];

/// An exact decimal with at most nine places, in units of 10⁻⁹.
fn decimal(s: &str, limit: u128) -> Result<u128, Error> {
    let invalid = || Error(format!("invalid or too large decimal: {s:?}"));
    let (whole, frac) = s.split_once('.').unwrap_or((s, ""));
    let digits = |p: &str| p.bytes().all(|b| b.is_ascii_digit());
    if whole.is_empty()
        || !digits(whole)
        || !digits(frac)
        || frac.len() > 9
        || (s.contains('.') && frac.is_empty())
    {
        return Err(invalid());
    }
    let whole: u128 = whole.parse().map_err(|_| invalid())?;
    require(whole <= limit, &invalid().0)?;
    let frac: u128 = format!("{frac:0<9}").parse().map_err(|_| invalid())?;
    let units = whole * SCALE + frac;
    require(units <= limit * SCALE, &invalid().0)?;
    Ok(units)
}

fn format_units(units: u128) -> String {
    let frac = units % SCALE;
    if frac == 0 {
        (units / SCALE).to_string()
    } else {
        format!(
            "{}.{}",
            units / SCALE,
            format!("{frac:09}").trim_end_matches('0')
        )
    }
}

/// The mass of one issue in units of 10⁻⁹ kg, rounded outward, or `None` for a
/// volume without a density.
fn mass(issue: &Issue, sources: &BTreeMap<String, Source>) -> Result<Option<(u128, u128)>, Error> {
    let v = decimal(&issue.quantity.value, MAX_QUANTITY)?;
    let density = match &issue.density {
        Some(d) => {
            let (min, max) = (decimal(&d.min, MAX_DENSITY)?, decimal(&d.max, MAX_DENSITY)?);
            require(min > 0 && min <= max, "invalid density range")?;
            mixture::validate::refs(&d.references, sources)?;
            Some((min, max))
        }
        None => None,
    };
    // Kilograms or litres, rounded outward.
    let (low, high) = match issue.quantity.unit {
        Unit::Kilogram | Unit::Litre => (v, v),
        Unit::Gram | Unit::Millilitre => (v / 1000, v.div_ceil(1000)),
        Unit::Tonne | Unit::CubicMetre => (v * 1000, v * 1000),
    };
    Ok(match issue.quantity.unit {
        Unit::Kilogram | Unit::Gram | Unit::Tonne => Some((low, high)),
        _ => density.map(|(min, max)| (low * min / SCALE, (high * max).div_ceil(SCALE))),
    })
}

/// The conversion a designation's note asks for, or whether it sets a condition
/// that only a reader of the law can settle.
enum Note<'a> {
    None,
    Convert(&'a str),
    Condition,
}

fn note(notes: &str) -> Note<'_> {
    if notes.is_empty() {
        return Note::None;
    }
    if let Some((before, _)) = notes.rsplit_once("に換算して")
        && let Some((_, element)) = before.rsplit_once('は')
    {
        return Note::Convert(element);
    }
    if notes.contains("水和水分を除いて") {
        return Note::Convert("anhydrous");
    }
    Note::Condition
}

/// Content of one issued item for one substance and designation.
struct Content {
    item: usize,
    /// Share of the item as disclosed, before any conversion.
    raw: Interval,
    /// Converted share; the lower bound is zero without a factor.
    counted: Interval,
}

struct Group {
    designation: Designation,
    contents: BTreeMap<String, Vec<Content>>,
    missing: BTreeMap<String, BTreeSet<&'static str>>,
}

/// One issued item with its total mass and expansion.
struct Issued {
    id: String,
    /// Sum of the known masses, in 10⁻⁹ kg.
    mass: (u128, u128),
    known: bool,
    missing: bool,
    expansion: Expansion,
}

fn add(total: &mut u128, value: u128) -> Result<(), Error> {
    *total = total
        .checked_add(value)
        .ok_or_else(|| Error("quantity overflow".into()))?;
    Ok(())
}

fn share_of(mass: u128, percent: Percent, up: bool) -> u128 {
    let full = u128::from(Percent::FULL_UNITS);
    let n = mass * u128::from(percent.units());
    if up { n.div_ceil(full) } else { n / full }
}

fn issued_items(request: &Request) -> Result<Vec<Issued>, Error> {
    require(!request.issues.is_empty(), "no issues")?;
    require(request.issues.len() <= MAX_ISSUES, "too many issues")?;
    if !request.sources.is_empty() {
        mixture::validate::sources(&request.sources)?;
    }
    let mut out: Vec<Issued> = Vec::new();
    let mut at: HashMap<&str, usize> = HashMap::new();
    for issue in &request.issues {
        let n = match at.get(issue.item.as_str()) {
            Some(&n) => n,
            None => {
                let expansion = Composition {
                    product: issue.item.clone(),
                    sources: request.sources.clone(),
                    items: request.items.clone(),
                }
                .expand()?;
                at.insert(&issue.item, out.len());
                out.push(Issued {
                    id: issue.item.clone(),
                    mass: (0, 0),
                    known: false,
                    missing: false,
                    expansion,
                });
                out.len() - 1
            }
        };
        match mass(issue, &request.sources)? {
            Some((low, high)) => {
                out[n].known = true;
                add(&mut out[n].mass.0, low)?;
                add(&mut out[n].mass.1, high)?;
            }
            None => out[n].missing = true,
        }
    }
    Ok(out)
}

/// Issued items that another issued item contains, directly or further down.
fn double_counting(request: &Request, issued: &[Issued]) -> Vec<Warning> {
    let items: HashMap<&str, &Item> = request.items.iter().map(|i| (i.id.as_str(), i)).collect();
    let ids: HashSet<&str> = issued.iter().map(|i| i.id.as_str()).collect();
    let mut warnings = Vec::new();
    for top in issued {
        let mut seen = HashSet::new();
        let mut stack = vec![top.id.as_str()];
        let mut found = BTreeSet::new();
        while let Some(id) = stack.pop() {
            for line in &items[id].lines {
                if let Component::Item { id: child } = &line.component
                    && seen.insert(child.as_str())
                {
                    if ids.contains(child.as_str()) {
                        found.insert(child.as_str());
                    }
                    stack.push(child);
                }
            }
        }
        warnings.extend(found.into_iter().map(|c| Warning {
            kind: "possible_double_counting",
            item: top.id.clone(),
            contains: c.into(),
        }));
    }
    warnings
}

fn factors(request: &Request) -> Result<HashMap<(&str, &str), &Conversion>, Error> {
    let mut factors = HashMap::new();
    for c in &request.conversions {
        require(is_valid_cas(&c.cas), "invalid conversion CAS number")?;
        require(
            c.denominator > 0 && c.numerator <= c.denominator,
            "conversion factor must be between 0 and 1",
        )?;
        mixture::validate::refs(&c.references, &request.sources)?;
        require(
            factors
                .insert((c.cas.as_str(), c.basis.as_str()), c)
                .is_none(),
            "duplicate conversion",
        )?;
    }
    Ok(factors)
}

/// Substances of the issued items by ordinance number, and the CAS numbers the
/// list does not have.
fn groups(
    request: &Request,
    catalog: &Catalog,
    issued: &[Issued],
) -> Result<(BTreeMap<String, Group>, BTreeSet<String>), Error> {
    let factors = factors(request)?;
    let mass_basis: HashSet<&str> = request
        .items
        .iter()
        .filter(|i| i.basis == Basis::MassPercent)
        .map(|i| i.id.as_str())
        .collect();
    let mut groups: BTreeMap<String, Group> = BTreeMap::new();
    let mut unlisted = BTreeSet::new();
    for (n, item) in issued.iter().enumerate() {
        for substance in &item.expansion.substances {
            let found = catalog.lookup(
                &Identifier::Cas(substance.cas.clone()),
                "JP",
                &catalog.snapshot().effective_from,
            )?;
            if found.matches.is_empty() {
                unlisted.insert(substance.cas.clone());
            }
            let by_mass = mass_basis.contains(item.id.as_str());
            let raw = if by_mass {
                substance.share.total.clone()
            } else {
                Interval::unknown()
            };
            for designation in found.matches.iter().flat_map(|m| &m.designations) {
                let group = groups
                    .entry(designation.ordinance_number.clone())
                    .or_insert_with(|| Group {
                        designation: designation.clone(),
                        contents: BTreeMap::new(),
                        missing: BTreeMap::new(),
                    });
                let missing = group.missing.entry(substance.cas.clone()).or_default();
                if !by_mass {
                    missing.insert("basis_not_mass");
                }
                let mut counted = raw.clone();
                match note(&designation.notes) {
                    Note::None => {}
                    Note::Convert(basis) => match factors.get(&(substance.cas.as_str(), basis)) {
                        Some(f) => {
                            let (num, den) = (u128::from(f.numerator), u128::from(f.denominator));
                            let units = |p: Percent| u128::from(p.units()) * num;
                            counted.min = Percent::from_units((units(raw.min) / den) as u64);
                            counted.max = Percent::from_units(units(raw.max).div_ceil(den) as u64);
                        }
                        None => {
                            missing.insert("conversion_missing");
                            counted.min = Percent::zero();
                        }
                    },
                    Note::Condition => {
                        missing.insert("condition_unconfirmed");
                        counted.min = Percent::zero();
                    }
                }
                group
                    .contents
                    .entry(substance.cas.clone())
                    .or_default()
                    .push(Content {
                        item: n,
                        raw: raw.clone(),
                        counted,
                    });
            }
        }
    }
    Ok((groups, unlisted))
}

/// The threshold of the product rule with the same ordinance number.
fn threshold(rules: &RuleSet, ordinance: &str) -> Result<Percent, Error> {
    let id = ordinance.split_once('-').and_then(|(table, n)| {
        let n: u32 = n.parse().ok()?;
        Some(format!("jp-prtr:appendix-{table}:{n}"))
    });
    rules
        .rules
        .iter()
        .find(|r| Some(&r.id) == id.as_ref())
        .map(|r| r.threshold.value)
        .ok_or_else(|| Error(format!("no threshold for ordinance number {ordinance}")))
}

#[derive(Clone, Copy, PartialEq)]
enum Side {
    Below,
    Above,
    Undecided,
}

/// Where each item stands for one ordinance number.
fn sides(group: &Group, issued: &[Issued], threshold: Percent) -> HashMap<usize, Side> {
    let mut sums: BTreeMap<usize, (u128, u128)> = BTreeMap::new();
    for c in group.contents.values().flatten() {
        let sum = sums.entry(c.item).or_default();
        sum.0 += u128::from(c.counted.min.units());
        sum.1 += u128::from(c.counted.max.units());
    }
    let limit = u128::from(threshold.units());
    sums.into_iter()
        .map(|(n, (low, mut high))| {
            if let Some(unknown) = &issued[n].expansion.unknown {
                high += u128::from(unknown.total.max.units());
            }
            let side = if low >= limit {
                Side::Above
            } else if high < limit {
                Side::Below
            } else {
                Side::Undecided
            };
            (n, side)
        })
        .collect()
}

fn row(
    cas: &str,
    group: &Group,
    issued: &[Issued],
    sides: &HashMap<usize, Side>,
    threshold: Percent,
    open_ended: bool,
) -> Result<Row, Error> {
    let mut reasons = group.missing[cas].clone();
    let not_reportable = group.designation.category == Category::ClassII;
    let unquantified =
        reasons.contains("conversion_missing") || reasons.contains("condition_unconfirmed");
    let (mut low, mut high) = (0, 0);
    let mut below = Vec::new();
    let mut undecided = Vec::new();
    let mut any_known = false;
    let mut bounded = !open_ended;
    for c in &group.contents[cas] {
        let item = &issued[c.item];
        match sides[&c.item] {
            Side::Below => {
                below.push(item.id.clone());
                any_known |= item.known;
                continue;
            }
            Side::Undecided => {
                undecided.push(item.id.clone());
                reasons.insert("threshold_undecided");
            }
            Side::Above => add(&mut low, share_of(item.mass.0, c.counted.min, false))?,
        }
        let top = if unquantified {
            c.raw.max
        } else {
            c.counted.max
        };
        add(&mut high, share_of(item.mass.1, top, true))?;
        any_known |= item.known;
        if item.missing {
            reasons.insert("density_missing");
            bounded = false;
        }
    }
    if open_ended {
        reasons.insert("unknown_composition");
    }
    let status = if not_reportable {
        Status::NotReportable
    } else if reasons.is_empty() {
        Status::Assessed
    } else {
        Status::NeedsInformation
    };
    let handled_kg = (!not_reportable && !unquantified && any_known).then(|| Range {
        min: format_units(low),
        max: bounded.then(|| format_units(high)),
    });
    Ok(Row {
        cas: cas.into(),
        designation: group.designation.clone(),
        status,
        reasons: reasons.into_iter().collect(),
        handled_kg,
        threshold_percent: threshold,
        below_threshold_items: below,
        undecided_items: undecided,
    })
}

/// Calculate the report. Thresholds and the substance list are the bundled
/// Japanese editions.
pub fn calculate(request: &Request) -> Result<Report, Error> {
    let catalog = Catalog::japan()?;
    let rules = RuleSet::japan_prtr()?;
    let snapshot = catalog.snapshot();
    require(
        (1900..=9998).contains(&request.fiscal_year),
        "fiscal year out of range",
    )?;
    let start: Date = format!("{}-04-01", request.fiscal_year).parse()?;
    let end: Date = format!("{}-03-31", request.fiscal_year + 1).parse()?;
    let issued = issued_items(request)?;
    let mut report = Report {
        fiscal_year: request.fiscal_year,
        status: Status::Assessed,
        snapshot_id: snapshot.id.clone(),
        reasons: Vec::new(),
        substances: Vec::new(),
        unknown_items: issued
            .iter()
            .filter(|i| i.expansion.unknown.is_some())
            .map(|i| i.id.clone())
            .collect(),
        not_in_source_list: Vec::new(),
        warnings: double_counting(request, &issued),
        limitations: LIMITATIONS.to_vec(),
        sources: std::iter::once(snapshot.source.clone())
            .chain(rules.sources.values().cloned())
            .collect(),
    };
    if start < snapshot.effective_from {
        // The bundled list was not in force for the whole year.
        report.status = Status::NeedsInformation;
        report.reasons.push("outside_snapshot_period");
        return Ok(report);
    }
    if end > snapshot.covered_through {
        report.reasons.push("outside_snapshot_period");
    }
    let (groups, unlisted) = groups(request, catalog, &issued)?;
    report.not_in_source_list = unlisted.into_iter().collect();
    let open_ended = !report.unknown_items.is_empty();
    for (ordinance, group) in &groups {
        let limit = threshold(&rules, ordinance)?;
        let sides = sides(group, &issued, limit);
        for cas in group.contents.keys() {
            report
                .substances
                .push(row(cas, group, &issued, &sides, limit, open_ended)?);
        }
    }
    report.substances.sort_by(|a, b| {
        (&a.cas, &a.designation.ordinance_number).cmp(&(&b.cas, &b.designation.ordinance_number))
    });
    if open_ended
        || report
            .substances
            .iter()
            .any(|r| r.status == Status::NeedsInformation)
    {
        report.status = Status::NeedsInformation;
    }
    Ok(report)
}

/// [`calculate`] on JSON.
pub fn handled_json(input: &str) -> Result<String, Error> {
    let request: Request = serde_json::from_str(input).map_err(|e| Error(e.to_string()))?;
    serde_json::to_string(&calculate(&request)?).map_err(|e| Error(e.to_string()))
}
