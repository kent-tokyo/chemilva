use crate::{JsResult, error};
use wasm_bindgen::prelude::*;

/// Expand a hierarchical formulation into per-substance ranges of the product.
/// A missing amount is never counted as zero.
#[wasm_bindgen]
pub fn composition_expand_json(input_json: &str) -> JsResult {
    chemilva_regulatory::composition::expand_json(input_json).map_err(error)
}
