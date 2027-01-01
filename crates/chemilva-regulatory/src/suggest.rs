//! Name candidates and the list of laws over the bundled Japanese lists. It only
//! proposes what the lists contain; it does not decide which substance was meant.
use crate::{
    Catalog, Date, Error,
    check::require,
    registry::{CoverageBasis, Law, Period, Registry},
};
use serde::Serialize;
use std::{collections::HashMap, sync::OnceLock};
use unicode_normalization::{IsNormalized, UnicodeNormalization, is_nfkc_quick};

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
    fold_plain(text).unwrap_or_else(|| fold_normalized(text))
}

/// [`fold`] for text made of the characters bundled names mostly hold: ASCII
/// and its full-width forms, which NFKC maps to it, and kana, kanji, small
/// Greek letters and punctuation, which NFKC leaves as they are and which have
/// no lower case. No Unicode table is consulted. `None` for any other character.
fn fold_plain(text: &str) -> Option<String> {
    let mut folded = String::with_capacity(text.len());
    for c in text.chars() {
        // The full-width forms are the ASCII ones to NFKC.
        let c = match c {
            '\u{ff01}'..='\u{ff5e}' => char::from_u32(c as u32 - 0xfee0)?,
            _ => c,
        };
        match c {
            '-' | '\u{2010}'..='\u{2015}' | '\u{2212}' | '\u{3000}' => {}
            '\0'..='\x7f' => {
                if !c.is_whitespace() {
                    folded.push(c.to_ascii_lowercase());
                }
            }
            '\u{30a1}'..='\u{30f6}' => folded.push(char::from_u32(c as u32 - 0x60)?),
            // Punctuation, brackets, small Greek letters, kana and kanji.
            '\u{3001}'
            | '\u{3002}'
            | '\u{3008}'..='\u{3011}'
            | '\u{3014}'
            | '\u{3015}'
            | '\u{03b1}'..='\u{03c9}'
            | '\u{3041}'..='\u{3096}'
            | '\u{30f7}'..='\u{30fc}'
            | '\u{4e00}'..='\u{9fff}' => folded.push(c),
            _ => return None,
        }
    }
    Some(folded)
}

fn fold_normalized(text: &str) -> String {
    // Most names are in this form already, and asking costs far less than
    // normalizing.
    if text.is_ascii() || is_nfkc_quick(text.chars()) == IsNormalized::Yes {
        fold_chars(text.chars())
    } else {
        fold_chars(text.nfkc())
    }
}

fn fold_chars(chars: impl Iterator<Item = char>) -> String {
    chars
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

/// Where one folded name lies in [`Index::text`].
struct Span {
    start: usize,
    entry: u32,
    name: u32,
    chars: u32,
}

struct Index {
    candidates: Vec<NameCandidate>,
    /// Every folded name, each followed by a NUL, so that one search covers
    /// them all.
    text: String,
    spans: Vec<Span>,
}

impl Index {
    fn new(entries: Vec<Indexed>) -> Self {
        let mut text = String::new();
        let mut spans = Vec::new();
        let mut candidates = Vec::with_capacity(entries.len());
        for (entry, indexed) in entries.into_iter().enumerate() {
            for (name, folded) in indexed.folded.into_iter().enumerate() {
                spans.push(Span {
                    start: text.len(),
                    entry: entry as u32,
                    name: name as u32,
                    chars: folded.chars().count() as u32,
                });
                text.push_str(&folded);
                text.push('\0');
            }
            candidates.push(indexed.candidate);
        }
        Self {
            candidates,
            text,
            spans,
        }
    }

    /// The best matching name of each entry that has one, in entry order: how it
    /// matches (exact, prefix, inside), its length and its position.
    fn matches(&self, query: &str) -> Vec<((u8, u32, u32), u32)> {
        let mut found: Vec<((u8, u32, u32), u32)> = Vec::new();
        // No name holds a NUL, and one in the query would match across names.
        if query.contains('\0') {
            return found;
        }
        let mut span = 0;
        let mut last = usize::MAX;
        for at in memchr::memmem::find_iter(self.text.as_bytes(), query) {
            // Positions only grow, so the search continues from the last one.
            span += self.spans[span..].partition_point(|s| s.start <= at) - 1;
            if span == last {
                continue;
            }
            last = span;
            let s = &self.spans[span];
            let end = self
                .spans
                .get(span + 1)
                .map_or(self.text.len(), |next| next.start)
                - 1;
            let kind = match () {
                _ if at != s.start => 2,
                _ if at + query.len() == end => 0,
                _ => 1,
            };
            let best = (kind, s.chars, s.name);
            match found.last_mut() {
                Some((old, entry)) if *entry == s.entry => *old = (*old).min(best),
                _ => found.push((best, s.entry)),
            }
        }
        found
    }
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

fn index() -> Result<&'static Index, Error> {
    static INDEX: OnceLock<Result<Index, Error>> = OnceLock::new();
    INDEX
        .get_or_init(|| {
            let mut builder = Builder::default();
            for s in Catalog::japan()?.rows() {
                let legal = s.designations().map(|d| d.legal_name);
                builder.add(
                    s.cas().into_iter().map(String::from).collect(),
                    s.name(),
                    std::iter::once(s.name()).chain(legal),
                    Law::JpPrtr,
                );
            }
            for (snapshot, entries) in Registry::japan()?.lists() {
                for e in entries {
                    builder.add(
                        e.cas_numbers().map(String::from).collect(),
                        e.legal_name(),
                        e.names().chain(std::iter::once(e.legal_name())),
                        snapshot.law,
                    );
                }
            }
            Ok(Index::new(builder.entries))
        })
        .as_ref()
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
    let index = index()?;
    let mut found: Vec<_> = index
        .matches(&query)
        .into_iter()
        .map(|(best, entry)| (best, &index.candidates[entry as usize]))
        .collect();
    found.sort_by(|a, b| (a.0, &a.1.cas_numbers).cmp(&(b.0, &b.1.cas_numbers)));
    Ok(found
        .into_iter()
        .take(limit)
        .map(|((_, _, matched), candidate)| {
            let matched = matched as usize;
            let mut candidate = candidate.clone();
            // The name that matched comes first.
            candidate.names[..=matched].rotate_right(1);
            candidate
        })
        .collect())
}

/// The laws that have a bundled list, with the period each edition covers.
pub fn bundled_laws() -> Result<Vec<BundledLaw>, Error> {
    let prtr = Catalog::japan()?.head();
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
    for s in Registry::japan()?.heads() {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_short_way_folds_as_the_long_way_does() {
        // Every character the short way takes, alone and between others.
        let taken = (0..=char::MAX as u32)
            .filter_map(char::from_u32)
            .filter(|c| fold_plain(&c.to_string()).is_some());
        let mut all = String::new();
        for c in taken {
            let text = format!("A{c}ア");
            assert_eq!(fold_plain(&text), Some(fold_normalized(&text)), "{c:?}");
            all.push(c);
        }
        assert_eq!(fold_plain(&all), Some(fold_normalized(&all)));
        assert!(all.chars().count() > 20_000);
        assert_eq!(fold_plain("ｱ"), None);
        assert_eq!(fold_plain("か\u{3099}"), None);
    }
}
