//! One JSON entry point for the command line and the language bindings.
use super::*;
use chemilva_core::Error;
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

#[derive(Debug, Deserialize)]
pub(crate) struct Precedences {
    pub columns: Vec<String>,
    pub rows: Vec<PrecedenceRow>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct PrecedenceRow {
    pub hazard: String,
    pub values: Vec<String>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct SegregationRows {
    pub rows: Vec<SegregationRow>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct SegregationRow {
    pub values: Vec<String>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct Tables {
    pub sources: Vec<SourceInfo>,
    pub precedence: Precedences,
    pub segregation: SegregationRows,
    pub vessel_segregation: SegregationRows,
    pub aircraft_segregation: SegregationRows,
}

static TABLES: LazyLock<Tables> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../data/us-tables.json"))
        .expect("bundled tables are valid")
});

pub(crate) fn tables() -> &'static Tables {
    &TABLES
}

#[derive(Debug, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Request {
    Lookup {
        number: String,
    },
    Search {
        name: String,
    },
    PackingGroup {
        measurements: Measurements,
    },
    Precedence {
        first: Hazard,
        second: Hazard,
    },
    Segregation {
        packages: Vec<Package>,
        #[serde(default)]
        mode: Mode,
    },
}

/// The carriage a segregation request is about.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    #[default]
    Highway,
    Vessel,
    Aircraft,
}

#[derive(Debug, Serialize)]
pub struct Response {
    pub result: serde_json::Value,
    pub sources: Vec<SourceInfo>,
    pub limitation: &'static str,
}

/// More rows than this are cut, and `truncated` says so.
const MAX_ROWS: usize = 200;

fn value(v: &impl Serialize) -> Result<serde_json::Value, Error> {
    serde_json::to_value(v).map_err(|e| Error(e.to_string()))
}

pub fn answer(request: &Request) -> Result<Response, Error> {
    let table = || vec![hazmat_table().source.clone()];
    let rows = |found: Vec<&Entry>| -> Result<serde_json::Value, Error> {
        let total = found.len();
        Ok(serde_json::json!({
            "total": total,
            "truncated": total > MAX_ROWS,
            "entries": value(&found.into_iter().take(MAX_ROWS).collect::<Vec<_>>())?,
        }))
    };
    let (result, sources) = match request {
        Request::Lookup { number } => (rows(lookup(number))?, table()),
        Request::Search { name } => (rows(search(name))?, table()),
        Request::PackingGroup { measurements } => {
            (value(&packing_groups(measurements))?, Vec::new())
        }
        Request::Precedence { first, second } => (
            value(&precedence(first, second)?)?,
            vec![tables().sources[0].clone()],
        ),
        Request::Segregation { packages, mode } => {
            let (result, source) = match mode {
                Mode::Highway => (value(&segregate(packages)?)?, 1),
                Mode::Vessel => (value(&segregate_vessel(packages)?)?, 2),
                Mode::Aircraft => (value(&segregate_aircraft(packages)?)?, 3),
            };
            let mut sources = table();
            sources.push(tables().sources[source].clone());
            (result, sources)
        }
    };
    Ok(Response {
        result,
        sources,
        limitation: LIMITATION,
    })
}

/// [`answer`] with JSON in and out.
pub fn answer_json(request_json: &str) -> Result<String, Error> {
    if request_json.len() > 1 << 20 {
        return Err(Error("request exceeds 1 MiB".into()));
    }
    let request: Request = serde_json::from_str(request_json).map_err(|e| Error(e.to_string()))?;
    serde_json::to_string(&answer(&request)?).map_err(|e| Error(e.to_string()))
}
