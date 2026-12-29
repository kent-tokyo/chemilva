//! Expansion of a hierarchical formulation (a product made of substances and of
//! other items) into per-substance concentration ranges.
//!
//! An amount that was not supplied is never counted as zero: it is 0 to 100
//! percent, and what a line list does not account for is reported as unknown.
//! Amounts on different bases are never multiplied or added without a supplied,
//! sourced conversion. Ranges are exact in [`Percent`] units; a product of
//! ranges rounds the lower bound down and the upper bound up.
use crate::{
    Error, Source,
    check::require,
    mixture::{self, Basis, Evidence, Interval, Percent},
};
use chematic_resolver::is_valid_cas;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};

/// Largest number of items on one path, counting the product.
pub const MAX_DEPTH: usize = 64;
/// Largest number of contributing paths in one expansion.
pub const MAX_PATHS: u64 = 100_000;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Composition {
    /// Id of the item to expand.
    pub product: String,
    /// Sources referred to by conversions.
    #[serde(default)]
    pub sources: BTreeMap<String, Source>,
    pub items: Vec<Item>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Item {
    pub id: String,
    pub basis: Basis,
    /// The lines are all of the item.
    #[serde(default)]
    pub composition_complete: bool,
    pub lines: Vec<Line>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Line {
    pub component: Component,
    /// Share of the item, on the item's basis. `None` if unknown.
    #[serde(default)]
    pub percent: Option<Interval>,
    /// The same share expressed on other bases.
    #[serde(default)]
    pub conversions: Vec<Conversion>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Component {
    Cas {
        cas: String,
    },
    Item {
        id: String,
    },
    Undisclosed {
        #[serde(default)]
        name: Option<String>,
    },
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Conversion {
    pub basis: Basis,
    pub percent: Interval,
    pub references: Vec<Evidence>,
}

/// One way an amount reaches the product.
#[derive(Debug, Clone, Serialize)]
pub struct Path {
    /// Item ids from the product down to the item holding the line.
    pub items: Vec<String>,
    /// Share of the product.
    pub interval: Interval,
    /// A missing amount, basis or part of a composition widened the interval.
    pub uncertain: bool,
    pub reasons: Vec<String>,
    pub references: Vec<Evidence>,
    /// Supplied name of an undisclosed line.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}
#[derive(Debug, Clone, Serialize)]
pub struct Share {
    /// Sum over the paths, capped at 100 percent.
    pub total: Interval,
    pub uncertain: bool,
    pub paths: Vec<Path>,
}
#[derive(Debug, Clone, Serialize)]
pub struct Substance {
    pub cas: String,
    #[serde(flatten)]
    pub share: Share,
}
#[derive(Debug, Clone, Serialize)]
pub struct Expansion {
    pub product: String,
    /// Basis of every interval below: the product's.
    pub basis: Basis,
    /// Disclosed substances in CAS order. A substance may also be part of
    /// `unknown`, so `total` is not an upper limit while `unknown` is present.
    pub substances: Vec<Substance>,
    /// Undisclosed lines and unlisted remainders.
    pub unknown: Option<Share>,
    pub sources: BTreeMap<String, Source>,
}

impl Composition {
    pub fn from_json(s: &str) -> Result<Self, Error> {
        let c: Self = serde_json::from_str(s).map_err(|e| Error(e.to_string()))?;
        c.validate()?;
        Ok(c)
    }

    pub fn expand(&self) -> Result<Expansion, Error> {
        let items = self.validate()?;
        let product = items[self.product.as_str()];
        let mut walk = Walk {
            items: &items,
            basis: product.basis,
            trail: Vec::new(),
            substances: BTreeMap::new(),
            unknown: Vec::new(),
        };
        walk.item(
            product,
            &Path {
                items: Vec::new(),
                interval: Interval {
                    min: Percent::full(),
                    max: Percent::full(),
                },
                uncertain: false,
                reasons: Vec::new(),
                references: Vec::new(),
                name: None,
            },
        );
        Ok(Expansion {
            product: self.product.clone(),
            basis: product.basis,
            substances: walk
                .substances
                .into_iter()
                .map(|(cas, paths)| Substance {
                    cas: cas.into(),
                    share: share(paths),
                })
                .collect(),
            unknown: (!walk.unknown.is_empty()).then(|| share(walk.unknown)),
            sources: self.sources.clone(),
        })
    }

    /// Checks everything, and returns the items by id.
    fn validate(&self) -> Result<HashMap<&str, &Item>, Error> {
        if !self.sources.is_empty() {
            mixture::validate::sources(&self.sources)?;
        }
        let mut items = HashMap::new();
        for item in &self.items {
            require(!item.id.trim().is_empty(), "empty item id")?;
            require(
                items.insert(item.id.as_str(), item).is_none(),
                &format!("duplicate item id: {}", item.id),
            )?;
        }
        require(
            items.contains_key(self.product.as_str()),
            &format!("product is not an item: {}", self.product),
        )?;
        for item in &self.items {
            self.lines(item, &items)?;
        }
        self.limits(&items)?;
        Ok(items)
    }

    fn lines(&self, item: &Item, items: &HashMap<&str, &Item>) -> Result<(), Error> {
        let at = |message: &str| format!("{message} in item {}", item.id);
        for line in &item.lines {
            match &line.component {
                Component::Cas { cas } => require(is_valid_cas(cas), &at("invalid CAS number"))?,
                Component::Item { id } => require(
                    items.contains_key(id.as_str()),
                    &at(&format!("unknown item {id}")),
                )?,
                Component::Undisclosed { .. } => {}
            }
            let converted = line.conversions.iter().map(|c| &c.percent);
            for i in line.percent.iter().chain(converted) {
                require(i.min <= i.max, &at("reversed concentration interval"))?;
            }
            let mut seen = vec![item.basis];
            for c in &line.conversions {
                require(!seen.contains(&c.basis), &at("duplicate conversion basis"))?;
                seen.push(c.basis);
                mixture::validate::refs(&c.references, &self.sources)?;
            }
        }
        // The supplied amounts, and then the amounts on the basis used here,
        // must be able to make up the item.
        let product = items[self.product.as_str()].basis;
        let supplied = item.lines.iter().map(|l| l.percent.clone());
        let used = item.lines.iter().map(|l| effective(item, l, product).0);
        for (low, high) in [
            totals(supplied.map(|i| i.unwrap_or_else(Interval::unknown))),
            totals(used),
        ] {
            require(
                low <= u128::from(Percent::FULL_UNITS),
                &at("minimum amounts exceed 100 percent"),
            )?;
            require(
                !item.composition_complete || high >= u128::from(Percent::FULL_UNITS),
                &at("maximum amounts of a complete composition are below 100 percent"),
            )?;
        }
        Ok(())
    }

    /// Refuses a cycle, and a tree too deep or too wide to list. Iterative, so
    /// that the input cannot exhaust the stack.
    fn limits(&self, items: &HashMap<&str, &Item>) -> Result<(), Error> {
        // id -> (depth, paths), filled after all of an item's children.
        let mut done: HashMap<&str, (usize, u64)> = HashMap::new();
        let mut open: HashSet<&str> = HashSet::new();
        for root in &self.items {
            let mut stack = vec![(root, 0)];
            while let Some((item, next)) = stack.pop() {
                let id = item.id.as_str();
                if done.contains_key(id) {
                    continue;
                }
                open.insert(id);
                let child = item.lines.iter().enumerate().skip(next).find_map(|(n, l)| {
                    match &l.component {
                        Component::Item { id } if !done.contains_key(id.as_str()) => {
                            Some((n, items[id.as_str()]))
                        }
                        _ => None,
                    }
                });
                if let Some((n, child)) = child {
                    stack.push((item, n + 1));
                    if open.contains(child.id.as_str()) {
                        let from = stack.iter().position(|(i, _)| i.id == child.id);
                        let mut cycle: Vec<_> = stack[from.unwrap_or(0)..]
                            .iter()
                            .map(|(i, _)| i.id.as_str())
                            .collect();
                        cycle.push(&child.id);
                        return Err(Error(format!("cycle of items: {}", cycle.join(" -> "))));
                    }
                    stack.push((child, 0));
                    continue;
                }
                let mut depth = 1;
                // One path more for an unlisted remainder.
                let mut paths = 1u64;
                for line in &item.lines {
                    let (d, p) = match &line.component {
                        Component::Item { id } => {
                            let (d, p) = done[id.as_str()];
                            (d + 1, p)
                        }
                        _ => (1, 1),
                    };
                    depth = depth.max(d);
                    paths = paths.saturating_add(p);
                }
                open.remove(id);
                done.insert(id, (depth, paths));
            }
        }
        let (depth, paths) = done[self.product.as_str()];
        require(depth <= MAX_DEPTH, "items are nested too deeply")?;
        require(paths <= MAX_PATHS, "too many contributing paths")
    }
}

fn totals(intervals: impl Iterator<Item = Interval>) -> (u128, u128) {
    let all: Vec<_> = intervals.collect();
    Interval::totals(all.iter())
}

/// The share of its item that a line stands for on `basis`, with why it is
/// wider than supplied, and the evidence of a conversion.
fn effective(
    item: &Item,
    line: &Line,
    basis: Basis,
) -> (Interval, Option<&'static str>, Vec<Evidence>) {
    if item.basis != basis {
        return match line.conversions.iter().find(|c| c.basis == basis) {
            Some(c) => (c.percent.clone(), None, c.references.clone()),
            None => (Interval::unknown(), Some("basis_not_converted"), Vec::new()),
        };
    }
    match &line.percent {
        Some(i) => (i.clone(), None, Vec::new()),
        None => (Interval::unknown(), Some("amount_missing"), Vec::new()),
    }
}

/// `part` of `whole`, rounded outward.
fn of(whole: &Interval, part: &Interval) -> Interval {
    let full = u128::from(Percent::FULL_UNITS);
    let product = |a: Percent, b: Percent| u128::from(a.units()) * u128::from(b.units());
    Interval {
        min: Percent::from_units((product(whole.min, part.min) / full) as u64),
        max: Percent::from_units(product(whole.max, part.max).div_ceil(full) as u64),
    }
}

fn share(paths: Vec<Path>) -> Share {
    let (low, high) = Interval::totals(paths.iter().map(|p| &p.interval));
    let cap = |n: u128| Percent::from_units(n.min(u128::from(Percent::FULL_UNITS)) as u64);
    Share {
        total: Interval {
            min: cap(low),
            max: cap(high),
        },
        uncertain: paths.iter().any(|p| p.uncertain),
        paths,
    }
}

struct Walk<'a> {
    items: &'a HashMap<&'a str, &'a Item>,
    basis: Basis,
    trail: Vec<String>,
    substances: BTreeMap<&'a str, Vec<Path>>,
    unknown: Vec<Path>,
}

impl<'a> Walk<'a> {
    /// `above` is the item's share of the product. Depth is bounded by
    /// `Composition::limits`.
    fn item(&mut self, item: &'a Item, above: &Path) {
        self.trail.push(item.id.clone());
        let mut used = Vec::new();
        for line in &item.lines {
            let (part, reason, references) = effective(item, line, self.basis);
            let mut path = above.clone();
            path.interval = of(&above.interval, &part);
            path.references.extend(references);
            path.items.clone_from(&self.trail);
            if let Some(reason) = reason {
                path.uncertain = true;
                add(&mut path.reasons, reason);
            }
            used.push(part);
            match &line.component {
                Component::Cas { cas } => self.substances.entry(cas).or_default().push(path),
                Component::Item { id } => self.item(self.items[id.as_str()], &path),
                Component::Undisclosed { name } => {
                    path.name.clone_from(name);
                    add(&mut path.reasons, "undisclosed_component");
                    self.unknown.push(path);
                }
            }
        }
        self.remainder(item, above, used);
        self.trail.pop();
    }

    /// What the lines of an incomplete item may leave unaccounted for.
    fn remainder(&mut self, item: &Item, above: &Path, used: Vec<Interval>) {
        let full = u128::from(Percent::FULL_UNITS);
        let supplied = item
            .lines
            .iter()
            .map(|l| l.percent.clone().unwrap_or_else(Interval::unknown));
        if item.composition_complete || totals(supplied).0 >= full {
            return;
        }
        let (low, high) = totals(used.into_iter());
        let rest = Interval {
            min: Percent::from_units(full.saturating_sub(high) as u64),
            max: Percent::from_units(full.saturating_sub(low) as u64),
        };
        if rest.max == Percent::zero() {
            return;
        }
        let mut path = above.clone();
        path.interval = of(&above.interval, &rest);
        path.items.clone_from(&self.trail);
        path.uncertain = true;
        add(&mut path.reasons, "unlisted_remainder");
        self.unknown.push(path);
    }
}

fn add(reasons: &mut Vec<String>, reason: &str) {
    if !reasons.iter().any(|r| r == reason) {
        reasons.push(reason.into());
    }
}

/// [`Composition::expand`] on JSON.
pub fn expand_json(input: &str) -> Result<String, Error> {
    let composition: Composition = serde_json::from_str(input).map_err(|e| Error(e.to_string()))?;
    serde_json::to_string(&composition.expand()?).map_err(|e| Error(e.to_string()))
}
