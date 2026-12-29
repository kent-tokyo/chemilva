//! Name candidates and the list of laws over the bundled Japanese lists. It only
//! proposes what the lists contain; it does not decide which substance was meant.
use crate::{
    Catalog, Date, Error,
    check::require,
    registry::{CoverageBasis, Law, Period, Registry},
};
use serde::Serialize;
use std::{collections::HashMap, sync::OnceLock};
use unicode_normalization::UnicodeNormalization;

/// Largest number of candidates one call returns.
const MAX_CANDIDATES: usize = 1000;

/// Entries of the bundled lists that share the same CAS numbers.
#[derive(Debug, Clone, Serialize)]
pub struct NameCandidate {
    /// All numbers of the entries, together. Empty when the list gives none.
    pub cas_numbers: Vec<String>,
    /// Names as the lists write them.
    pub names: Vec<String>,
    /// Laws whose bundled lists have these entries, in any edition, whether or
    /// not in effect on a given date.
    pub laws: Vec<Law>,
}

#[derive(Debug, Clone, Serialize)]
pub struct BundledEdition {
    pub snapshot_id: String,
    pub coverage: Period,
    /// `None` for the PRTR/SDS list, which is one verified list.
    pub basis: Option<CoverageBasis>,
    /// Last date the edition was verified for. `None` for a projection of
    /// enacted amendments, which `coverage` alone bounds.
    pub verified_through: Option<Date>,
}

#[derive(Debug, Clone, Serialize)]
pub struct BundledLaw {
    pub law: Law,
    pub jurisdiction: &'static str,
    /// `true` if `Registry::screen` answers for it. The PRTR/SDS list is
    /// looked up with `Catalog::lookup` instead.
    pub screen: bool,
    pub editions: Vec<BundledEdition>,
}

/// Folds width (including half-width kana), case, kana and hyphens, and drops
/// spaces.
fn fold(text: &str) -> String {
    text.nfkc()
        .filter(|c| !c.is_whitespace() && !matches!(c, '-' | '\u{2010}'..='\u{2015}' | '\u{2212}'))
        .map(|c| match c {
            '\u{30a1}'..='\u{30f6}' => char::from_u32(c as u32 - 0x60).unwrap_or(c),
            _ => c,
        })
        .flat_map(char::to_lowercase)
        .collect()
}

struct Indexed {
    candidate: NameCandidate,
    folded: Vec<String>,
}

#[derive(Default)]
struct Builder {
    entries: Vec<Indexed>,
    /// (CAS numbers, or the legal name when there are none) -> position.
    positions: HashMap<(Vec<String>, String), usize>,
}

impl Builder {
    fn add<'a>(
        &mut self,
        mut cas: Vec<String>,
        legal_name: &str,
        names: impl Iterator<Item = &'a str>,
        law: Law,
    ) {
        cas.sort();
        cas.dedup();
        let unnumbered = if cas.is_empty() {
            fold(legal_name)
        } else {
            String::new()
        };
        let next = self.entries.len();
        let at = *self
            .positions
            .entry((cas.clone(), unnumbered))
            .or_insert(next);
        if at == next {
            self.entries.push(Indexed {
                candidate: NameCandidate {
                    cas_numbers: cas,
                    names: Vec::new(),
                    laws: Vec::new(),
                },
                folded: Vec::new(),
            });
        }
        let entry = &mut self.entries[at];
        if !entry.candidate.laws.contains(&law) {
            entry.candidate.laws.push(law);
        }
        for name in names {
            if !entry.candidate.names.iter().any(|n| n == name) {
                entry.candidate.names.push(name.into());
                entry.folded.push(fold(name));
            }
        }
    }
}

fn index() -> Result<&'static [Indexed], Error> {
    static INDEX: OnceLock<Result<Vec<Indexed>, Error>> = OnceLock::new();
    INDEX
        .get_or_init(|| {
            let mut builder = Builder::default();
            for s in &Catalog::japan()?.snapshot().substances {
                let legal = s.designations.iter().map(|d| d.legal_name.as_str());
                builder.add(
                    s.cas.iter().cloned().collect(),
                    &s.name,
                    std::iter::once(s.name.as_str()).chain(legal),
                    Law::JpPrtr,
                );
            }
            for snapshot in Registry::japan()?.snapshots() {
                for e in &snapshot.entries {
                    builder.add(
                        e.cas_numbers.clone(),
                        &e.legal_name,
                        e.names
                            .iter()
                            .chain(std::iter::once(&e.legal_name))
                            .map(String::as_str),
                        snapshot.law,
                    );
                }
            }
            Ok(builder.entries)
        })
        .as_ref()
        .map(Vec::as_slice)
        .map_err(Clone::clone)
}

/// Entries of the bundled lists with a name containing `text`: exact names
/// first, then names starting with it, then the others, shorter names first. An
/// entry's own name ranks before a legal name it is listed under.
pub fn suggest_names(text: &str, limit: usize) -> Result<Vec<NameCandidate>, Error> {
    require(text.len() <= 4096, "text exceeds 4096 bytes")?;
    require(
        (1..=MAX_CANDIDATES).contains(&limit),
        "limit must be from 1 to 1000",
    )?;
    let query = fold(text);
    require(!query.is_empty(), "empty text")?;
    let mut found: Vec<_> = index()?
        .iter()
        .filter_map(|entry| {
            let best = entry
                .folded
                .iter()
                .enumerate()
                .filter(|(_, name)| name.contains(&query))
                .map(|(n, name)| {
                    let kind = match name {
                        _ if *name == query => 0,
                        _ if name.starts_with(&query) => 1,
                        _ => 2,
                    };
                    (kind, name.chars().count(), n)
                })
                .min()?;
            Some((best, &entry.candidate))
        })
        .collect();
    found.sort_by(|a, b| (a.0, &a.1.cas_numbers).cmp(&(b.0, &b.1.cas_numbers)));
    Ok(found
        .into_iter()
        .take(limit)
        .map(|((_, _, matched), candidate)| {
            let mut candidate = candidate.clone();
            // The name that matched comes first.
            candidate.names[..=matched].rotate_right(1);
            candidate
        })
        .collect())
}

/// The laws that have a bundled list, with the period each edition covers.
pub fn bundled_laws() -> Result<Vec<BundledLaw>, Error> {
    let prtr = Catalog::japan()?.snapshot();
    let mut list = vec![BundledLaw {
        law: Law::JpPrtr,
        jurisdiction: Law::JpPrtr.jurisdiction(),
        screen: false,
        editions: vec![BundledEdition {
            snapshot_id: prtr.id.clone(),
            coverage: Period {
                from: prtr.effective_from.clone(),
                until: None,
            },
            basis: None,
            verified_through: Some(prtr.covered_through.clone()),
        }],
    }];
    for s in Registry::japan()?.snapshots() {
        let edition = BundledEdition {
            snapshot_id: s.id.clone(),
            coverage: s.coverage.clone(),
            basis: Some(s.coverage_basis),
            verified_through: (s.coverage_basis == CoverageBasis::VerifiedEdition)
                .then(|| s.source.retrieved_on.clone()),
        };
        match list.iter_mut().find(|l| l.law == s.law) {
            Some(law) => law.editions.push(edition),
            None => list.push(BundledLaw {
                law: s.law,
                jurisdiction: s.law.jurisdiction(),
                screen: true,
                editions: vec![edition],
            }),
        }
    }
    Ok(list)
}
