use crate::{JsResult, error, identifier, json, parse};
use chemilva_ghs::Catalog;
use wasm_bindgen::prelude::*;

/// Look up published GHS classifications in a local dataset array. No GHS
/// database is bundled, so the last argument is required.
#[wasm_bindgen]
pub fn ghs_lookup_json(
    query_json: &str,
    jurisdiction: &str,
    as_of: &str,
    datasets_json: Option<String>,
) -> JsResult {
    let datasets =
        datasets_json.ok_or_else(|| error("supply an explicit locally acquired GHS dataset"))?;
    GhsCatalog::new(&datasets)?.lookup(query_json, jurisdiction, as_of)
}

/// Display name of a GHS endpoint key in `ja`, `en`, `zh-cn`, `zh-tw` or
/// `ko`; `undefined` for an unknown key.
#[wasm_bindgen]
pub fn ghs_endpoint_label(key: &str, lang: &str) -> JsResult<Option<String>> {
    Ok(chemilva_ghs::endpoint_label(key, parse(lang)?).map(Into::into))
}

/// Reusable index over a local GHS dataset array.
#[wasm_bindgen]
pub struct GhsCatalog {
    inner: Catalog,
}

#[wasm_bindgen]
impl GhsCatalog {
    #[wasm_bindgen(constructor)]
    pub fn new(datasets_json: &str) -> JsResult<GhsCatalog> {
        let inner = Catalog::from_json(datasets_json).map_err(error)?;
        Ok(Self { inner })
    }

    pub fn lookup(&self, query_json: &str, jurisdiction: &str, as_of: &str) -> JsResult {
        let result = self
            .inner
            .lookup(&identifier(query_json)?, jurisdiction, &parse(as_of)?)
            .map_err(error)?;
        json(&result)
    }
}

/// Official wording of a hazard or precautionary statement code; `undefined`
/// when the sources give none. See `STATEMENT_LANGUAGES` for the languages.
#[wasm_bindgen]
pub fn ghs_statement(code: &str, lang: &str) -> JsResult<Option<String>> {
    Ok(chemilva_ghs::statement(code, lang)
        .map_err(error)?
        .map(Into::into))
}

/// The signal word `danger` or `warning` in one language.
#[wasm_bindgen]
pub fn ghs_signal_word(signal: &str, lang: &str) -> JsResult<Option<String>> {
    Ok(chemilva_ghs::signal_word(parse(signal)?, lang)
        .map_err(error)?
        .map(Into::into))
}

/// SDS section (`"2"`) or subsection (`"2.2"`) title in an EU language, `ko` or `zh-tw`.
#[wasm_bindgen]
pub fn ghs_sds_heading(number: &str, lang: &str) -> JsResult<Option<String>> {
    Ok(chemilva_ghs::sds_heading(number, lang)
        .map_err(error)?
        .map(Into::into))
}

/// Language of an SDS text, from the section titles it prints.
#[wasm_bindgen]
pub fn ghs_detect_sds_language(text: &str) -> Option<String> {
    chemilva_ghs::detect_sds_language(text).map(Into::into)
}
