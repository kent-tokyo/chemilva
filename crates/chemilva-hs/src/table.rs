use crate::Level;
use crate::text::Names;
use crate::{Basis, Code, Dataset, Direction, Entry, Lookup, Match, Node, Search, State, text};
use chemilva_core::{Date, Error};
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

const JP_IMPORT: &str = include_str!("../data/jp-import.json");
const JP_EXPORT: &str = include_str!("../data/jp-export.json");

/// A validated tariff table, indexed by code.
#[derive(Debug, Clone)]
pub struct Table {
    /// Shared, so that a clone costs nothing.
    data: Arc<Data>,
}

#[derive(Debug)]
struct Data {
    dataset: Dataset,
    /// Every code and its node, in code order.
    index: Vec<(Code, usize)>,
    /// The names of each node in the form a search compares, made by the first
    /// search.
    names: OnceLock<Names>,
    /// What lies under each code, made by the first question about it.
    under: OnceLock<HashMap<Code, Under>>,
}

/// The nodes under one code, by position, in the order of the table.
#[derive(Debug, Default)]
struct Under {
    children: Vec<usize>,
    /// The statistical lines, however far below.
    statistical: Vec<usize>,
}

/// The node of a code.
fn position(index: &[(Code, usize)], code: &Code) -> Option<usize> {
    let at = index.binary_search_by(|(c, _)| c.cmp(code)).ok()?;
    Some(index[at].1)
}

impl Table {
    /// The bundled Japan Customs table for imports or exports.
    pub fn japan(direction: Direction) -> Result<Self, Error> {
        static IMPORT: OnceLock<Result<Table, Error>> = OnceLock::new();
        static EXPORT: OnceLock<Result<Table, Error>> = OnceLock::new();
        let (table, json) = match direction {
            Direction::Import => (&IMPORT, JP_IMPORT),
            Direction::Export => (&EXPORT, JP_EXPORT),
        };
        table.get_or_init(|| Self::from_json(json)).clone()
    }

    pub fn from_json(json: &str) -> Result<Self, Error> {
        Self::new(serde_json::from_str(json).map_err(|e| Error(e.to_string()))?)
    }

    pub fn new(dataset: Dataset) -> Result<Self, Error> {
        let d = &dataset;
        if d.schema_version != 1
            || d.id.is_empty()
            || d.jurisdiction.is_empty()
            || d.hs_edition.is_empty()
            || d.effective_from >= d.effective_until
            || d.nodes.is_empty()
        {
            return Err(Error("invalid tariff dataset metadata".into()));
        }
        if d.sources.is_empty()
            || d.sources.iter().any(|s| {
                s.sha256.len() != 64
                    || !s.sha256.bytes().all(|b| b.is_ascii_hexdigit())
                    || !s.url.starts_with("https://")
                    || !s.terms_url.starts_with("https://")
                    || s.attribution.trim().is_empty()
            })
        {
            return Err(Error("invalid tariff source provenance".into()));
        }
        let mut index: Vec<(Code, usize)> = d
            .nodes
            .iter()
            .enumerate()
            .map(|(i, node)| (node.code.clone(), i))
            .collect();
        // Stable, so a code listed twice keeps the order of its nodes.
        index.sort_by(|a, b| a.0.cmp(&b.0));
        let empty = d.nodes.iter().position(|node| node.name.trim().is_empty());
        let duplicate = index
            .windows(2)
            .filter(|pair| pair[0].0 == pair[1].0)
            .map(|pair| pair[1].1)
            .min();
        // The first node at fault is the one reported.
        if let Some(i) = empty
            && duplicate.is_none_or(|j| i <= j)
        {
            return Err(Error(format!("empty description: {}", d.nodes[i].code)));
        }
        if let Some(j) = duplicate {
            return Err(Error(format!("duplicate code: {}", d.nodes[j].code)));
        }
        for (code, _) in &index {
            if code
                .parent()
                .is_some_and(|p| position(&index, &p).is_none())
            {
                return Err(Error(format!("code without its parent: {code}")));
            }
        }
        Ok(Self {
            data: Arc::new(Data {
                dataset,
                index,
                names: OnceLock::new(),
                under: OnceLock::new(),
            }),
        })
    }

    pub fn dataset(&self) -> &Dataset {
        &self.data.dataset
    }

    fn names(&self) -> &Names {
        self.data.names.get_or_init(|| {
            Names::new(self.data.dataset.nodes.iter().map(|node| {
                // A heading covers more than any one name it lists.
                let split = node.code.level() != Level::Heading;
                let mut names = text::variants(&node.name, split);
                if let Some(en) = node.name_en.as_deref() {
                    names.extend(text::variants(en, split));
                }
                names
            }))
        })
    }

    fn under(&self, code: &Code) -> Option<&Under> {
        self.data
            .under
            .get_or_init(|| {
                let mut under: HashMap<Code, Under> = HashMap::new();
                for (i, node) in self.data.dataset.nodes.iter().enumerate() {
                    let mut next = node.code.parent();
                    let direct = next.clone();
                    while let Some(code) = next {
                        next = code.parent();
                        let entry = under.entry(code.clone()).or_default();
                        if direct.as_ref() == Some(&code) {
                            entry.children.push(i);
                        }
                        if node.code.level() == Level::Statistical {
                            entry.statistical.push(i);
                        }
                    }
                }
                under
            })
            .get(code)
    }

    /// The statistical lines of a code: itself, if it is one, or those below it.
    pub(crate) fn statistical(&self, code: &Code) -> impl Iterator<Item = &Node> {
        let nodes = &self.data.dataset.nodes;
        let own = (code.level() == Level::Statistical)
            .then(|| position(&self.data.index, code))
            .flatten();
        let below = self.under(code).map_or(&[][..], |u| &u.statistical[..]);
        own.into_iter()
            .chain(below.iter().copied())
            .map(move |i| &nodes[i])
    }

    pub(crate) fn basis(&self, as_of: &Date) -> Basis {
        let d = &self.data.dataset;
        Basis {
            table_id: d.id.clone(),
            jurisdiction: d.jurisdiction.clone(),
            direction: d.direction,
            hs_edition: d.hs_edition.clone(),
            as_of: as_of.clone(),
            verified_on: d.verified_on.clone(),
            newer_than_verification: as_of > &d.verified_on,
            sources: d.sources.clone(),
        }
    }

    pub(crate) fn covers(&self, day: &Date) -> bool {
        day >= &self.data.dataset.effective_from && day < &self.data.dataset.effective_until
    }

    fn entry(node: &Node) -> Entry {
        Entry {
            level: node.code.level(),
            node: node.clone(),
        }
    }

    fn ancestors(&self, code: &Code) -> Vec<Entry> {
        let mut result = Vec::new();
        let mut next = code.parent();
        while let Some(code) = next {
            if let Some(i) = position(&self.data.index, &code) {
                result.push(Self::entry(&self.data.dataset.nodes[i]));
            }
            next = code.parent();
        }
        result.reverse();
        result
    }

    /// Look up one code. A chapter the table does not hold is `OutOfScope`.
    pub fn lookup(&self, code: &Code, as_of: &Date) -> Lookup {
        let mut result = Lookup {
            state: State::OutsideSourcePeriod,
            code: code.clone(),
            entry: None,
            ancestors: Vec::new(),
            children: Vec::new(),
            basis: self.basis(as_of),
        };
        if !self.covers(as_of) {
            return result;
        }
        if let Some(i) = position(&self.data.index, code) {
            result.state = State::Found;
            result.entry = Some(Self::entry(&self.data.dataset.nodes[i]));
            result.ancestors = self.ancestors(code);
            result.children = self.under(code).map_or_else(Vec::new, |u| {
                u.children
                    .iter()
                    .map(|&i| Self::entry(&self.data.dataset.nodes[i]))
                    .collect()
            });
        } else {
            let chapter_held = self
                .data
                .index
                .iter()
                .any(|(c, _)| c.chapter() == code.chapter());
            result.state = if chapter_held {
                State::NotFound
            } else {
                State::OutOfScope
            };
        }
        result
    }

    /// Find lines whose own Japanese or English description matches. Parent
    /// descriptions are returned with each match but are not searched.
    pub fn search(&self, query: &str, as_of: &Date, limit: usize) -> Result<Search, Error> {
        let folded = text::fold(query);
        if folded.is_empty() {
            return Err(Error("empty search text".into()));
        }
        let mut result = Search {
            state: State::OutsideSourcePeriod,
            query: query.into(),
            total: 0,
            matches: Vec::new(),
            basis: self.basis(as_of),
        };
        if !self.covers(as_of) {
            return Ok(result);
        }
        let mut hits: Vec<_> = self
            .names()
            .matches(&folded)
            .into_iter()
            .map(|(kind, i)| (kind, &self.data.dataset.nodes[i]))
            .collect();
        // Better match first, then the more general code.
        hits.sort_by_key(|(kind, n)| (*kind, n.code.as_str().len(), n.code.clone()));
        result.total = hits.len();
        result.state = if hits.is_empty() {
            State::NotFound
        } else {
            State::Found
        };
        result.matches = hits
            .into_iter()
            .take(limit)
            .map(|(kind, node)| Match {
                kind,
                entry: Self::entry(node),
                ancestors: self.ancestors(&node.code),
            })
            .collect();
        Ok(result)
    }
}
