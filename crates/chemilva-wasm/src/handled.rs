use crate::{JsResult, error};
use wasm_bindgen::prelude::*;

/// Annual handled amount per listed substance (Japan PRTR/SDS law) from issued
/// quantities and formulations. A missing value is never counted as zero.
#[wasm_bindgen]
pub fn prtr_handled_json(input_json: &str) -> JsResult {
    chemilva_regulatory::handled::handled_json(input_json).map_err(error)
}
