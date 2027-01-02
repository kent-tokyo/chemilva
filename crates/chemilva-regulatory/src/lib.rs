//! Offline regulatory **list screening**, not a legal-compliance decision.
//!
//! The bundled NITE list maps confirmed CAS numbers and Japanese names to
//! Japan's Chemical Release and Transfer Register / SDS designations. No
//! network access, hazard prediction, salt stripping or fuzzy matching occurs.
//!
//! ```
//! use chemilva_regulatory::{Catalog, Identifier, Status};
//! let result = Catalog::japan().unwrap().lookup(
//!     &Identifier::Cas("71-43-2".into()), "JP", &"2026-12-27".parse().unwrap()
//! ).unwrap();
//! assert_eq!(result.matches[0].cas.as_deref(), Some("71-43-2"));
//! assert_eq!(result.status, Status::NeedsReview);
//! ```
#![forbid(unsafe_code)]

mod bundled;
mod check;
pub mod composition;
pub mod handled;
mod labels;
pub mod mixture;
mod model;
#[cfg(feature = "structure")]
mod pfas;
pub mod registry;
mod suggest;
mod validate;
use check::Key;
pub use chemilva_core::{Date, Error, Identifier, Lang, Source};
pub use labels::label;
pub use model::*;
#[cfg(feature = "structure")]
pub use pfas::*;
use std::{collections::HashMap, sync::OnceLock};
pub use suggest::{BundledEdition, BundledLaw, NameCandidate, bundled_laws, suggest_names};

/// Validated, indexed snapshot, reusable across an entire substance master.
pub struct Catalog {
    /// The list, with no substances where `rows` holds them.
    snapshot: Snapshot,
    rows: Vec<bundled::RawSubstance<'static>>,
    /// The bundled list as the public type, made when it is first asked for.
    full: OnceLock<Snapshot>,
    cas: HashMap<String, Vec<usize>>,
    /// Built by the first lookup by name, which a CAS lookup does not need.
    names: OnceLock<HashMap<String, Vec<usize>>>,
}

impl Catalog {
    /// Load a locally supplied snapshot in the same versioned JSON schema.
    pub fn from_json(json: &str) -> Result<Self, Error> {
        let snapshot: Snapshot = serde_json::from_str(json).map_err(|e| Error(e.to_string()))?;
        Self::new(snapshot, Vec::new())
    }

    fn new(snapshot: Snapshot, rows: Vec<bundled::RawSubstance<'static>>) -> Result<Self, Error> {
        let mut catalog = Self {
            snapshot,
            rows,
            full: OnceLock::new(),
            cas: HashMap::new(),
            names: OnceLock::new(),
        };
        validate::validate(&catalog.snapshot, catalog.rows())?;
        let mut cas: HashMap<String, Vec<usize>> = HashMap::with_capacity(catalog.len());
        for (i, row) in catalog.rows().enumerate() {
            if let Some(c) = row.cas() {
                match cas.get_mut(c) {
                    Some(positions) => positions.push(i),
                    None => {
                        cas.insert(c.into(), vec![i]);
                    }
                }
            }
        }
        catalog.cas = cas;
        Ok(catalog)
    }

    fn len(&self) -> usize {
        self.snapshot.substances.len() + self.rows.len()
    }

    fn row(&self, i: usize) -> bundled::Row<'_> {
        match self.rows.get(i) {
            Some(row) => bundled::Row::Raw(row),
            None => bundled::Row::Owned(&self.snapshot.substances[i]),
        }
    }

    pub(crate) fn rows(&self) -> impl ExactSizeIterator<Item = bundled::Row<'_>> {
        (0..self.len()).map(|i| self.row(i))
    }

    /// The list without asking for its substances.
    pub(crate) fn head(&self) -> &Snapshot {
        &self.snapshot
    }

    fn names(&self) -> &HashMap<String, Vec<usize>> {
        self.names.get_or_init(|| {
            let mut names: HashMap<String, Vec<usize>> = HashMap::new();
            for (i, row) in self.rows().enumerate() {
                let legal_names = row.designations().map(|d| d.legal_name);
                for key in check::name_keys(std::iter::once(row.name()).chain(legal_names)) {
                    names.entry(key).or_default().push(i);
                }
            }
            names
        })
    }

    /// Bundled edition, parsed and indexed once per process. Failure is returned
    /// instead of panicking, including if a future bundled data edit is invalid.
    pub fn japan() -> Result<&'static Self, Error> {
        static JP: OnceLock<Result<Catalog, Error>> = OnceLock::new();
        JP.get_or_init(|| {
            let raw: bundled::RawSnapshot =
                serde_json::from_str(include_str!("../data/jp-kakanho.json"))
                    .map_err(|e| Error(e.to_string()))?;
            let (head, rows) = raw.split();
            Self::new(head, rows)
        })
        .as_ref()
        .map_err(Clone::clone)
    }

    pub fn snapshot(&self) -> &Snapshot {
        if self.rows.is_empty() {
            return &self.snapshot;
        }
        self.full.get_or_init(|| Snapshot {
            substances: self.rows().map(bundled::Row::to_substance).collect(),
            ..self.snapshot.clone()
        })
    }

    /// Names are normalized exactly as in the resolver (width, hyphens and spaces).
    /// No spelling, salt, hydrate or isomer inference is performed. Every
    /// candidate is returned; a legal group name may match many substances.
    pub fn lookup(
        &self,
        query: &Identifier,
        jurisdiction: &str,
        as_of: &Date,
    ) -> Result<LookupResult, Error> {
        let indices = match check::key(query, "empty substance name")? {
            Key::Cas(cas) => self.cas.get(cas),
            Key::Name(name) => self.names().get(&name),
        };
        let s = &self.snapshot;
        let mut result = LookupResult {
            query: query.clone(),
            jurisdiction: jurisdiction.into(),
            as_of: as_of.clone(),
            snapshot_id: s.id.clone(),
            effective_from: s.effective_from.clone(),
            covered_through: s.covered_through.clone(),
            status: Status::InsufficientInformation,
            reasons: Vec::new(),
            matches: Vec::new(),
            sources: vec![s.source.clone()],
        };
        if jurisdiction != s.jurisdiction {
            result.reasons.push(Reason::UnsupportedJurisdiction);
        } else if as_of < &s.effective_from {
            result.reasons.push(Reason::OutsideSnapshotPeriod);
        } else {
            // A date after the last verification is still answered from this
            // edition, and says so.
            if as_of > &s.covered_through {
                result.reasons.push(Reason::OutsideSnapshotPeriod);
            }
            if let Some(indices) = indices {
                result.status = Status::NeedsReview;
                result.matches = indices
                    .iter()
                    .map(|&i| self.row(i).to_substance())
                    .collect();
                result
                    .reasons
                    .extend([Reason::SourceListMatch, Reason::ConditionsNotEvaluated]);
                if matches!(query, Identifier::Name(_)) && indices.len() > 1 {
                    result.reasons.push(Reason::AmbiguousName);
                }
            } else {
                result.reasons.push(Reason::NotInSourceList);
            }
        }
        Ok(result)
    }

    /// Preserve input order and per-record errors; build the catalog only once.
    pub fn lookup_many(
        &self,
        queries: &[Identifier],
        jurisdiction: &str,
        as_of: &Date,
    ) -> Vec<Result<LookupResult, Error>> {
        queries
            .iter()
            .map(|q| self.lookup(q, jurisdiction, as_of))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bundled_list_read_in_place_is_the_list_read_whole() {
        let whole = Catalog::from_json(include_str!("../data/jp-kakanho.json")).unwrap();
        let in_place = Catalog::japan().unwrap();
        assert_eq!(
            serde_json::to_string(in_place.snapshot()).unwrap(),
            serde_json::to_string(whole.snapshot()).unwrap()
        );
    }
}
