use crate::{JsResult, error};
use chemilva_classify::{RuleBook, classify_explained_json, classify_json};
use wasm_bindgen::prelude::*;

fn book(rule_book: &str) -> Result<RuleBook, wasm_bindgen::JsValue> {
    match rule_book {
        "clp" => Ok(RuleBook::Clp),
        "jis" => Ok(RuleBook::Jis),
        _ => Err(error("unknown rule book; use 'clp' or 'jis'")),
    }
}

/// Classify a mixture from ingredient categories and concentrations by the CLP
/// calculation rules (`rule_book` is `"clp"` or `"jis"`). Not a classification decision:
/// data that are missing give `undetermined`, never "not classified".
#[wasm_bindgen]
pub fn classify_mixture_json(mixture_json: &str, rule_book: &str) -> JsResult {
    classify_json(mixture_json, book(rule_book)?).map_err(error)
}

/// `classify_mixture_json` with, for each result held because the concentration
/// ranges reach different results, what would settle it (`resolution`).
#[wasm_bindgen]
pub fn classify_mixture_explained_json(mixture_json: &str, rule_book: &str) -> JsResult {
    classify_explained_json(mixture_json, book(rule_book)?).map_err(error)
}
