use crate::bundled::Row;
use crate::check::{self, require};
use crate::{Error, Snapshot};
use chematic_resolver::is_valid_cas;
use std::collections::HashSet;

/// `s` is the header of the list and `rows` its substances.
pub(crate) fn validate<'a>(
    s: &Snapshot,
    rows: impl ExactSizeIterator<Item = Row<'a>>,
) -> Result<(), Error> {
    require(s.schema_version == 1, "unsupported snapshot schema")?;
    require(!s.id.trim().is_empty(), "empty snapshot id")?;
    require(
        s.jurisdiction == "JP" && s.law == "JP-PRTR-SDS",
        "unsupported law or jurisdiction",
    )?;
    require(!s.amendment.trim().is_empty(), "missing amendment")?;
    require(
        s.effective_from <= s.covered_through && s.covered_through <= s.source.retrieved_on,
        "invalid snapshot period",
    )?;
    check::source(
        &s.source,
        "invalid source SHA-256",
        "missing HTTPS source or terms URL",
        "missing source attribution or transformation",
    )?;
    require(rows.len() > 0, "empty snapshot")?;
    let mut ids = HashSet::with_capacity(rows.len());
    for r in rows {
        require(
            !r.chrip_id().is_empty() && ids.insert(r.chrip_id()),
            "empty or duplicate CHRIP id",
        )?;
        require(
            !r.name().trim().is_empty() && r.source_row() >= 2,
            "missing substance name or source row",
        )?;
        require(
            r.cas().is_none_or(is_valid_cas),
            "invalid source CAS number",
        )?;
        require(r.designations().next().is_some(), "missing designations")?;
        for d in r.designations() {
            require(
                !d.management_number.is_empty()
                    && d.management_number.bytes().all(|b| b.is_ascii_digit()),
                "invalid management number",
            )?;
            require(
                !d.legal_name.trim().is_empty() && !d.ordinance_number.trim().is_empty(),
                "missing legal designation",
            )?;
        }
    }
    Ok(())
}
