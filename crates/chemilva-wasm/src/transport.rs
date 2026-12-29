use crate::{JsResult, error};
use chemilva_transport::jp_road::check_json;
use wasm_bindgen::prelude::*;

/// Check a road load of Fire Service Act dangerous goods in Japan. Not a
/// compliance decision: facts that are missing are reported as such.
#[wasm_bindgen]
pub fn check_jp_road_transport_json(load_json: &str) -> JsResult {
    check_json(load_json).map_err(error)
}

/// Look up Japan's list of goods for carriage by air. The request has an `op`:
/// `lookup` or `search`.
#[wasm_bindgen]
pub fn jp_air_transport_json(request_json: &str) -> JsResult {
    chemilva_transport::jp_air::answer_json(request_json).map_err(error)
}

/// Look up Japan's list of dangerous goods for carriage by sea. The request
/// has an `op`: `lookup` or `search`.
#[wasm_bindgen]
pub fn jp_ship_transport_json(request_json: &str) -> JsResult {
    chemilva_transport::jp_ship::answer_json(request_json).map_err(error)
}

/// Answer a question about the US rules of 49 CFR. The request has an `op`:
/// `lookup`, `search`, `packing_group`, `precedence` or `segregation`
/// (`mode`: `highway`, `vessel` or `aircraft`).
#[wasm_bindgen]
pub fn us49_transport_json(request_json: &str) -> JsResult {
    chemilva_transport::us49::answer_json(request_json).map_err(error)
}
