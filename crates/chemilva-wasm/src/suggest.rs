use crate::{JsResult, error, json};
use wasm_bindgen::prelude::*;

/// Substances in the bundled lists with a name containing `text`. Candidates
/// only: it does not decide which substance was meant.
#[wasm_bindgen]
pub fn regulatory_suggest_json(text: &str, limit: u32) -> JsResult {
    json(&chemilva_regulatory::suggest_names(text, limit as usize).map_err(error)?)
}

/// The laws that have a bundled list, with the period each edition covers.
#[wasm_bindgen]
pub fn regulatory_laws_json() -> JsResult {
    json(&chemilva_regulatory::bundled_laws().map_err(error)?)
}
