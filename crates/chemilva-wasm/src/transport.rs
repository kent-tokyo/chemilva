use crate::{JsResult, error};
use chemilva_transport::jp_road::check_json;
use wasm_bindgen::prelude::*;

/// Check a road load of Fire Service Act dangerous goods in Japan. Not a
/// compliance decision: facts that are missing are reported as such.
#[wasm_bindgen]
pub fn check_jp_road_transport_json(load_json: &str) -> JsResult {
    check_json(load_json).map_err(error)
}
