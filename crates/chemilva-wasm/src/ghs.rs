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
