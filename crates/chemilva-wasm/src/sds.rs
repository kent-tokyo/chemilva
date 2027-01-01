use crate::{JsResult, error, json};
use wasm_bindgen::prelude::*;

/// Check a structured SDS for consistency; not legal approval.
#[wasm_bindgen]
pub fn sds_validate_json(document_json: &str) -> JsResult {
    chemilva_sds::validate_json(document_json).map_err(error)
}

/// The same checks with an outcome for each area.
#[wasm_bindgen]
pub fn sds_validate_detailed_json(document_json: &str) -> JsResult {
    let document = chemilva_sds::StructuredDocument::from_json(document_json).map_err(error)?;
    json(&document.validate_detailed())
}

/// Read the composition section of the text of a supplier's SDS. The input is
/// `{"text": "..."}`, `{"lines": [{"location": "p.1", "text": "..."}]}` or
/// `{"pages": [{"words": [{"text": "...", "box": [0, 0, 1, 1], "confidence": 0.9}]}]}`;
/// `as_of` adds an identity check of each CAS number and name.
#[wasm_bindgen]
pub fn sds_extract_json(input_json: &str, as_of: Option<String>) -> JsResult {
    chemilva_sds::extract_json(input_json, as_of.as_deref()).map_err(error)
}

/// Whether the text layer of a page is too thin or garbled to read, so that it
/// should be recognised from its image.
#[wasm_bindgen]
pub fn sds_needs_ocr(page_text: &str) -> bool {
    chemilva_sds::needs_ocr(page_text)
}

/// Read and write back a document without adding missing information.
#[wasm_bindgen]
pub fn sds_roundtrip_json(document_json: &str) -> JsResult {
    chemilva_sds::StructuredDocument::from_json(document_json)
        .and_then(|d| d.to_json())
        .map_err(error)
}

/// Compare section 14 with the US Hazardous Materials Table; a difference asks
/// for review.
#[wasm_bindgen]
pub fn sds_check_us49_json(document_json: &str) -> JsResult {
    chemilva_sds::check_us49_json(document_json).map_err(error)
}

/// Differences between two revisions.
#[wasm_bindgen]
pub fn sds_compare_json(old_json: &str, new_json: &str) -> JsResult {
    chemilva_sds::compare_json(old_json, new_json).map_err(error)
}

/// Check identities and screen every component against the Japanese lists.
#[wasm_bindgen]
pub fn sds_screen_json(document_json: &str, as_of: &str) -> JsResult {
    chemilva_sds::screen_json(document_json, as_of).map_err(error)
}

/// Effect of a revised list on a JSON array of documents.
#[wasm_bindgen]
pub fn sds_assess_changes_json(
    documents_json: &str,
    previous_json: &str,
    current_json: &str,
) -> JsResult {
    chemilva_sds::assess_changes_json(documents_json, previous_json, current_json).map_err(error)
}

/// Read MHLW SDS exchange-format JSON, with an optional source record.
#[wasm_bindgen]
pub fn sds_from_mhlw_json(mhlw_json: &str, source_json: Option<String>) -> JsResult {
    chemilva_sds::from_mhlw_json(mhlw_json, source_json.as_deref()).map_err(error)
}

/// Write MHLW SDS exchange-format JSON and list what it cannot carry.
#[wasm_bindgen]
pub fn sds_to_mhlw_json(document_json: &str) -> JsResult {
    chemilva_sds::to_mhlw_json(document_json).map_err(error)
}

/// H and P statement texts of MHLW exchange-format JSON compared with the
/// published wording, as a JSON array.
#[wasm_bindgen]
pub fn sds_check_statements_json(mhlw_json: &str, lang: &str) -> JsResult {
    json(&chemilva_sds::check_statement_texts(mhlw_json, lang).map_err(error)?)
}

/// MHLW exchange-format JSON with the published statement wording filled in.
#[wasm_bindgen]
pub fn sds_with_published_statements_json(mhlw_json: &str, lang: &str) -> JsResult {
    chemilva_sds::with_published_statements(mhlw_json, lang).map_err(error)
}
