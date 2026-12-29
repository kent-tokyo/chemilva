use crate::{JsResult, error};
use chemilva_classify::{RuleBook, classify_json};
use wasm_bindgen::prelude::*;

/// Classify a mixture from ingredient categories and concentrations by the CLP
/// calculation rules (`rule_book` is `"clp"` or `"jis"`). Not a classification decision:
/// data that are missing give `undetermined`, never "not classified".
#[wasm_bindgen]
pub fn classify_mixture_json(mixture_json: &str, rule_book: &str) -> JsResult {
    let book = match rule_book {
        "clp" => RuleBook::Clp,
        "jis" => RuleBook::Jis,
        _ => return Err(error("unknown rule book; use 'clp' or 'jis'")),
    };
    classify_json(mixture_json, book).map_err(error)
}
