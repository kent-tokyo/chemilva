//! One JSON entry point for the command line and the language bindings.
use super::*;
use crate::us49::SourceInfo;
use chemilva_core::Error;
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
}

/// More rows than this are cut, and `truncated` says so.
const MAX_ROWS: usize = 200;

pub fn answer(request: &Request) -> Response {
    let mut entries = match request {
        Request::Lookup { number } => lookup(number),
        Request::Search { name } => search(name),
    };
    let total = entries.len();
    entries.truncate(MAX_ROWS);
    Response {
        total,
        truncated: total > MAX_ROWS,
        entries,
        sources: vec![ship_table().source.clone()],
        limitation: LIMITATION,
    }
}

/// [`answer`] with JSON in and out.
pub fn answer_json(request_json: &str) -> Result<String, Error> {
    if request_json.len() > 1 << 20 {
        return Err(Error("request exceeds 1 MiB".into()));
    }
    let request: Request = serde_json::from_str(request_json).map_err(|e| Error(e.to_string()))?;
    serde_json::to_string(&answer(&request)).map_err(|e| Error(e.to_string()))
}
