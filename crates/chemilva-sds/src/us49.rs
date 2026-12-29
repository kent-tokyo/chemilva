//! Compare section 14 with the US Hazardous Materials Table (49 CFR 172.101).
//!
//! A difference asks for review; it is not a finding that the SDS is wrong,
//! because section 14 may follow the IMDG Code, the IATA regulations, ADR or
//! Japanese rules, whose entries differ from the US ones. The result is
//! separate from [`crate::ValidationReport`], which it does not change.
use crate::{Error, StructuredDocument, Transport};
use chemilva_transport::us49::{Entry, LIMITATION, SourceInfo, hazmat_table, lookup};
use serde::Serialize;
use std::collections::BTreeSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TransportStatus {
    /// Nothing supplied differs from the table.
    Consistent,
    NeedsReview,
    /// No UN number to look up.
    NotEvaluated,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TransportFinding {
    pub code: String,
    /// Member of section 14.
    pub field: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct TransportCheck {
    pub status: TransportStatus,
    pub findings: Vec<TransportFinding>,
    /// Table rows with the UN number.
    pub rows: Vec<Entry>,
    pub source: SourceInfo,
    pub limitation: &'static str,
}

fn squash(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/// Whether `declared` is the row's name, one of its alternatives joined by
/// "or", or either of those followed by a technical name in parentheses.
fn names_match(declared: &str, row: &str) -> bool {
    let row = squash(row);
    let declared = squash(declared);
    let without_technical = declared
        .strip_suffix(')')
        .and_then(|d| d.rsplit_once(" ("))
        .map(|(head, _)| head);
    let matches = |d: &str| row == d || row.split(" or ").any(|part| part == d);
    matches(&declared) || without_technical.is_some_and(matches)
}

fn check(t: &Transport) -> (TransportStatus, Vec<TransportFinding>, Vec<&'static Entry>) {
    let mut findings = Vec::new();
    let mut add = |code: &str, field: &str, message: String| {
        findings.push(TransportFinding {
            code: code.into(),
            field: field.into(),
            message,
        })
    };
    let Some(number) = t.un_number.as_deref().filter(|n| !n.trim().is_empty()) else {
        return (TransportStatus::NotEvaluated, findings, Vec::new());
    };
    let rows = lookup(number);
    if rows.is_empty() {
        add(
            "un_number_not_in_table",
            "un_number",
            format!("{number} is not in the US table"),
        );
        return (TransportStatus::NeedsReview, findings, rows);
    }
    if t.regulated == Some(false) {
        add(
            "listed_but_not_regulated",
            "regulated",
            "marked not regulated, but the UN number is in the table".into(),
        );
    }
    // Narrow to the rows with the declared name and packing group, if any.
    let mut candidates = rows.clone();
    if let Some(name) = t.proper_shipping_name.as_deref() {
        let named: Vec<_> = candidates
            .iter()
            .copied()
            .filter(|e| names_match(name, &e.name))
            .collect();
        if named.is_empty() {
            add(
                "shipping_name_differs",
                "proper_shipping_name",
                "no row with this UN number has this shipping name".into(),
            );
        } else {
            candidates = named;
        }
    }
    let groups: BTreeSet<&str> = candidates
        .iter()
        .map(|e| e.packing_group.as_str())
        .filter(|g| !g.is_empty())
        .collect();
    match t.packing_group.as_deref() {
        Some(g) if groups.contains(g) => candidates.retain(|e| e.packing_group == g),
        Some(g) => add(
            "packing_group_differs",
            "packing_group",
            format!("{g} is not a packing group of this entry"),
        ),
        None if !groups.is_empty() => add(
            "packing_group_missing",
            "packing_group",
            "the entry has a packing group".into(),
        ),
        None => {}
    }
    if let Some(class) = t.hazard_class.as_deref()
        && !candidates.iter().any(|e| e.class == class.trim())
    {
        add(
            "hazard_class_differs",
            "hazard_class",
            format!("{class} is not the class of this entry"),
        );
    }
    let declared: BTreeSet<&str> = t.subsidiary_classes.iter().map(|c| c.trim()).collect();
    fn subsidiary(e: &Entry) -> BTreeSet<&str> {
        e.labels
            .iter()
            .map(String::as_str)
            .filter(|l| *l != e.class)
            .collect()
    }
    if !candidates.iter().any(|e| subsidiary(e) == declared) {
        add(
            "subsidiary_class_differs",
            "subsidiary_classes",
            "the subsidiary classes differ from the entry's labels".into(),
        );
    }
    let status = if findings.is_empty() {
        TransportStatus::Consistent
    } else {
        TransportStatus::NeedsReview
    };
    (status, findings, rows)
}

/// Compare section 14 of `document` with the US table. Marine pollutant and
/// special provisions are not checked.
pub fn check_us49(document: &StructuredDocument) -> TransportCheck {
    let (status, findings, rows) = match &document.details.transport {
        Some(t) => check(t),
        None => (TransportStatus::NotEvaluated, Vec::new(), Vec::new()),
    };
    TransportCheck {
        status,
        findings,
        rows: rows.into_iter().cloned().collect(),
        source: hazmat_table().source.clone(),
        limitation: LIMITATION,
    }
}

/// [`check_us49`] with JSON in and out.
pub fn check_us49_json(document_json: &str) -> Result<String, Error> {
    let document = StructuredDocument::from_json(document_json)?;
    serde_json::to_string(&check_us49(&document)).map_err(|e| Error(e.to_string()))
}
