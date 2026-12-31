//! JavaScript bindings for Chemilva. Inputs and results are JSON strings with
//! the same schema as Rust, Python and the CLI; errors are thrown as strings.
//! No network access.
//!
//! The functions that `chematic-wasm` offered as opt-in features keep their
//! names and arguments.
#![forbid(unsafe_code)]

use wasm_bindgen::prelude::*;

mod classify;
mod composition;
mod ghs;
mod handled;
mod hs;
mod regulatory;
mod sds;
mod suggest;
mod transport;

type JsResult<T = String> = Result<T, JsValue>;

fn error(e: impl std::fmt::Display) -> JsValue {
    JsValue::from_str(&e.to_string())
}

fn json(value: &impl serde::Serialize) -> JsResult {
    serde_json::to_string(value).map_err(error)
}

fn parse<T: std::str::FromStr<Err: std::fmt::Display>>(value: &str) -> JsResult<T> {
    value.parse().map_err(error)
}

/// A CAS or name query: `{"cas":"71-43-2"}` or `{"name":"benzene"}`.
fn identifier(query_json: &str) -> JsResult<chemilva_regulatory::Identifier> {
    if query_json.len() > 4096 {
        return Err(error("query exceeds 4096 bytes"));
    }
    serde_json::from_str(query_json).map_err(error)
}
