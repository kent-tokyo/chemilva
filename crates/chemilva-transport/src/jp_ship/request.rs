//! One JSON entry point for the command line and the language bindings.
use super::table::{edition_on, newest_source};
use super::*;
use crate::{Edition, edition::split_as_of, us49::SourceInfo};
use chemilva_core::{Date, Error};
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Request {
    Lookup { number: String },
    Search { name: String },
}

#[derive(Debug, Serialize)]
pub struct Response {
    pub total: usize,
    pub truncated: bool,
    pub entries: Vec<&'static Entry>,
    pub sources: Vec<SourceInfo>,
    pub limitation: &'static str,
    /// The date asked about; `None` when the request gave none, so the caller
    /// has to compare it with `edition`.
    pub as_of: Option<Date>,
    /// The days on which the bundled edition applies.
    pub edition: &'static Edition,
}

/// More rows than this are cut, and `truncated` says so.
const MAX_ROWS: usize = 200;

pub fn answer(request: &Request) -> Response {
    let (newest, edition) = edition_on(None).expect("the newest table");
    answer_in(request, newest, edition)
}

fn answer_in(request: &Request, newest: bool, edition: &'static Edition) -> Response {
    // A lookup in the newest table reads only the rows it answers with.
    let table = || {
        ship_table_on(Some(&edition.effective_from))
            .expect("its own first day")
            .0
    };
    let (mut entries, source) = match request {
        Request::Lookup { number } if newest => (lookup(number), newest_source()),
        Request::Lookup { number } => (lookup_in(table(), number), &table().source),
        Request::Search { name } => (search_in(table(), name), &table().source),
    };
    let total = entries.len();
    entries.truncate(MAX_ROWS);
    Response {
        total,
        truncated: total > MAX_ROWS,
        entries,
        sources: vec![source.clone()],
        limitation: LIMITATION,
        as_of: None,
        edition,
    }
}

/// [`answer`] with JSON in and out. The request may carry an `as_of` date
/// (`YYYY-MM-DD`), which selects the edition; a date before the earliest one is
/// an error.
pub fn answer_json(request_json: &str) -> Result<String, Error> {
    if request_json.len() > 1 << 20 {
        return Err(Error("request exceeds 1 MiB".into()));
    }
    let (as_of, request) = split_as_of(request_json)?;
    let request: Request = serde_json::from_value(request).map_err(|e| Error(e.to_string()))?;
    let (newest, edition) = edition_on(as_of.as_ref())?;
    let response = Response {
        as_of,
        ..answer_in(&request, newest, edition)
    };
    serde_json::to_string(&response).map_err(|e| Error(e.to_string()))
}
