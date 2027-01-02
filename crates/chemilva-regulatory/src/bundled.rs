//! Rows of the bundled lists, read in place. Reading a list into owned strings
//! costs more than anything else in loading it, and most rows are never asked
//! for, so the text stays where it is and a row is copied when it is answered
//! with. Lists a caller supplies are read into the public types as they are.

use crate::registry::{Entry, Period, RegistrySnapshot, Scope};
use crate::{Category, Date, Designation, Snapshot, Source, Substance};
use serde::Deserialize;
use std::{borrow::Cow, collections::BTreeMap};

/// A string of the bundled text, owned only where it holds an escape.
#[derive(Debug, Deserialize)]
pub(crate) struct Text<'a>(#[serde(borrow)] Cow<'a, str>);

impl std::ops::Deref for Text<'_> {
    type Target = str;
    fn deref(&self) -> &str {
        &self.0
    }
}

impl Text<'_> {
    fn owned(&self) -> String {
        self.0.as_ref().to_string()
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawDesignation<'a> {
    #[serde(borrow)]
    management_number: Text<'a>,
    category: Category,
    #[serde(borrow)]
    ordinance_number: Text<'a>,
    #[serde(borrow)]
    legal_name: Text<'a>,
    #[serde(borrow)]
    notes: Text<'a>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawSubstance<'a> {
    #[serde(borrow)]
    chrip_id: Text<'a>,
    #[serde(borrow)]
    cas: Option<Text<'a>>,
    #[serde(borrow)]
    name: Text<'a>,
    #[serde(borrow)]
    cas_identity_note: Text<'a>,
    #[serde(borrow)]
    designations: Vec<RawDesignation<'a>>,
    source_row: usize,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawSnapshot<'a> {
    schema_version: u32,
    id: String,
    jurisdiction: String,
    law: String,
    amendment: String,
    effective_from: Date,
    covered_through: Date,
    source: Source,
    #[serde(borrow)]
    substances: Vec<RawSubstance<'a>>,
}

impl<'a> RawSnapshot<'a> {
    /// The header of the list, without its rows, and the rows.
    pub(crate) fn split(self) -> (Snapshot, Vec<RawSubstance<'a>>) {
        let head = Snapshot {
            schema_version: self.schema_version,
            id: self.id,
            jurisdiction: self.jurisdiction,
            law: self.law,
            amendment: self.amendment,
            effective_from: self.effective_from,
            covered_through: self.covered_through,
            source: self.source,
            substances: Vec::new(),
        };
        (head, self.substances)
    }
}

/// One substance, of either kind of list.
#[derive(Clone, Copy)]
pub(crate) enum Row<'a> {
    Owned(&'a Substance),
    Raw(&'a RawSubstance<'static>),
}

/// The management number, legal name and ordinance number of a designation.
pub(crate) struct Legal<'a> {
    pub management_number: &'a str,
    pub legal_name: &'a str,
    pub ordinance_number: &'a str,
}

impl<'a> Row<'a> {
    pub(crate) fn chrip_id(self) -> &'a str {
        match self {
            Row::Owned(s) => &s.chrip_id,
            Row::Raw(s) => &s.chrip_id,
        }
    }
    pub(crate) fn cas(self) -> Option<&'a str> {
        match self {
            Row::Owned(s) => s.cas.as_deref(),
            Row::Raw(s) => s.cas.as_deref(),
        }
    }
    pub(crate) fn name(self) -> &'a str {
        match self {
            Row::Owned(s) => &s.name,
            Row::Raw(s) => &s.name,
        }
    }
    pub(crate) fn source_row(self) -> usize {
        match self {
            Row::Owned(s) => s.source_row,
            Row::Raw(s) => s.source_row,
        }
    }
    pub(crate) fn designations(self) -> impl Iterator<Item = Legal<'a>> {
        let (owned, raw): (&'a [Designation], &'a [RawDesignation<'static>]) = match self {
            Row::Owned(s) => (&s.designations, &[]),
            Row::Raw(s) => (&[], &s.designations),
        };
        let owned = owned.iter().map(|d| Legal {
            management_number: &d.management_number,
            legal_name: &d.legal_name,
            ordinance_number: &d.ordinance_number,
        });
        owned.chain(raw.iter().map(|d| Legal {
            management_number: &d.management_number,
            legal_name: &d.legal_name,
            ordinance_number: &d.ordinance_number,
        }))
    }
    pub(crate) fn to_substance(self) -> Substance {
        match self {
            Row::Owned(s) => s.clone(),
            Row::Raw(s) => Substance {
                chrip_id: s.chrip_id.owned(),
                cas: s.cas.as_ref().map(Text::owned),
                name: s.name.owned(),
                cas_identity_note: s.cas_identity_note.owned(),
                designations: s
                    .designations
                    .iter()
                    .map(|d| Designation {
                        management_number: d.management_number.owned(),
                        category: d.category,
                        ordinance_number: d.ordinance_number.owned(),
                        legal_name: d.legal_name.owned(),
                        notes: d.notes.owned(),
                    })
                    .collect(),
                source_row: s.source_row,
            },
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawEntry<'a> {
    #[serde(borrow)]
    id: Text<'a>,
    #[serde(borrow)]
    names: Vec<Text<'a>>,
    #[serde(borrow)]
    cas_numbers: Vec<Text<'a>>,
    #[serde(borrow)]
    legal_name: Text<'a>,
    #[serde(borrow)]
    designation: Text<'a>,
    #[serde(borrow)]
    codes: BTreeMap<&'a str, Text<'a>>,
    #[serde(borrow)]
    notes: Text<'a>,
    scope: Scope,
    effective: Period,
    announced_on: Option<Date>,
    #[serde(borrow)]
    source_locator: Text<'a>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawRegistrySnapshot<'a> {
    schema_version: u32,
    id: String,
    law: crate::registry::Law,
    coverage: Period,
    coverage_basis: crate::registry::CoverageBasis,
    source: Source,
    #[serde(borrow)]
    entries: Vec<RawEntry<'a>>,
}

impl<'a> RawRegistrySnapshot<'a> {
    pub(crate) fn split(self) -> (RegistrySnapshot, Vec<RawEntry<'a>>) {
        let head = RegistrySnapshot {
            schema_version: self.schema_version,
            id: self.id,
            law: self.law,
            coverage: self.coverage,
            coverage_basis: self.coverage_basis,
            source: self.source,
            entries: Vec::new(),
        };
        (head, self.entries)
    }
}

/// One legal entry, of either kind of list.
#[derive(Clone, Copy)]
pub(crate) enum EntryRow<'a> {
    Owned(&'a Entry),
    Raw(&'a RawEntry<'static>),
}

impl<'a> EntryRow<'a> {
    pub(crate) fn id(self) -> &'a str {
        match self {
            EntryRow::Owned(e) => &e.id,
            EntryRow::Raw(e) => &e.id,
        }
    }
    pub(crate) fn legal_name(self) -> &'a str {
        match self {
            EntryRow::Owned(e) => &e.legal_name,
            EntryRow::Raw(e) => &e.legal_name,
        }
    }
    pub(crate) fn designation(self) -> &'a str {
        match self {
            EntryRow::Owned(e) => &e.designation,
            EntryRow::Raw(e) => &e.designation,
        }
    }
    pub(crate) fn source_locator(self) -> &'a str {
        match self {
            EntryRow::Owned(e) => &e.source_locator,
            EntryRow::Raw(e) => &e.source_locator,
        }
    }
    pub(crate) fn effective(self) -> &'a Period {
        match self {
            EntryRow::Owned(e) => &e.effective,
            EntryRow::Raw(e) => &e.effective,
        }
    }
    pub(crate) fn names(self) -> impl Iterator<Item = &'a str> {
        let (owned, raw): (&'a [String], &'a [Text<'static>]) = match self {
            EntryRow::Owned(e) => (&e.names, &[]),
            EntryRow::Raw(e) => (&[], &e.names),
        };
        owned
            .iter()
            .map(String::as_str)
            .chain(raw.iter().map(|t| &**t))
    }
    pub(crate) fn cas_numbers(self) -> impl Iterator<Item = &'a str> {
        let (owned, raw): (&'a [String], &'a [Text<'static>]) = match self {
            EntryRow::Owned(e) => (&e.cas_numbers, &[]),
            EntryRow::Raw(e) => (&[], &e.cas_numbers),
        };
        owned
            .iter()
            .map(String::as_str)
            .chain(raw.iter().map(|t| &**t))
    }
    pub(crate) fn codes(self) -> impl Iterator<Item = (&'a str, &'a str)> {
        let (owned, raw) = match self {
            EntryRow::Owned(e) => (Some(&e.codes), None),
            EntryRow::Raw(e) => (None, Some(&e.codes)),
        };
        owned
            .into_iter()
            .flatten()
            .map(|(k, v)| (k.as_str(), v.as_str()))
            .chain(raw.into_iter().flatten().map(|(k, v)| (*k, &**v)))
    }
    pub(crate) fn to_entry(self) -> Entry {
        match self {
            EntryRow::Owned(e) => e.clone(),
            EntryRow::Raw(e) => Entry {
                id: e.id.owned(),
                names: e.names.iter().map(Text::owned).collect(),
                cas_numbers: e.cas_numbers.iter().map(Text::owned).collect(),
                legal_name: e.legal_name.owned(),
                designation: e.designation.owned(),
                codes: e
                    .codes
                    .iter()
                    .map(|(k, v)| (k.to_string(), v.owned()))
                    .collect(),
                notes: e.notes.owned(),
                scope: e.scope,
                effective: e.effective.clone(),
                announced_on: e.announced_on.clone(),
                source_locator: e.source_locator.owned(),
            },
        }
    }
}
