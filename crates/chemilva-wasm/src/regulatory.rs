use crate::{JsResult, error, identifier, json, parse};
use chemilva_regulatory::{
    Catalog,
    mixture::{Mixture, RuleSet},
    registry::{Law, Registry},
};
use wasm_bindgen::prelude::*;

fn law(code: &str) -> JsResult<Law> {
    serde_json::from_value(code.into()).map_err(error)
}

/// Look up the bundled Japanese PRTR/SDS list on a date.
#[wasm_bindgen]
pub fn regulatory_lookup_json(query_json: &str, jurisdiction: &str, as_of: &str) -> JsResult {
    let result = Catalog::japan()
        .map_err(error)?
        .lookup(&identifier(query_json)?, jurisdiction, &parse(as_of)?)
        .map_err(error)?;
    json(&result)
}

/// Screen one law on a date, in the bundled Japanese lists or in a local
/// snapshot array.
#[wasm_bindgen]
pub fn regulatory_screen_json(
    query_json: &str,
    law: &str,
    as_of: &str,
    snapshots_json: Option<String>,
) -> JsResult {
    RegulatoryRegistry::new(snapshots_json)?.screen(query_json, law, as_of)
}

/// Look up a source identifier other than a CAS number in a local snapshot
/// array.
#[wasm_bindgen]
pub fn regulatory_code_lookup_json(
    namespace: &str,
    value: &str,
    law: &str,
    as_of: &str,
    snapshots_json: String,
) -> JsResult {
    RegulatoryRegistry::new(Some(snapshots_json))?.screen_code(namespace, value, law, as_of)
}

/// Evaluate a mixture against local rules, or the bundled Japanese PRTR/SDS
/// product rules. Missing facts are reported, not guessed.
#[wasm_bindgen]
pub fn mixture_evaluate_json(
    mixture_json: &str,
    as_of: &str,
    rules_json: Option<String>,
) -> JsResult {
    let mixture = Mixture::from_json(mixture_json).map_err(error)?;
    let rules = match rules_json {
        Some(text) => RuleSet::from_json(&text),
        None => RuleSet::japan_prtr(),
    }
    .map_err(error)?;
    json(&rules.evaluate(&mixture, &parse(as_of)?).map_err(error)?)
}

/// Display name of a law, status or reason code in `ja`, `en`, `zh-cn`,
/// `zh-tw` or `ko`; `undefined` for an unknown code.
#[wasm_bindgen]
pub fn regulatory_label(code: &str, lang: &str) -> JsResult<Option<String>> {
    Ok(chemilva_regulatory::label(code, parse(lang)?).map(Into::into))
}

/// Reusable index over the bundled Japanese lists (no argument) or a local
/// snapshot array.
#[wasm_bindgen]
pub struct RegulatoryRegistry {
    local: Option<Registry>,
}

#[wasm_bindgen]
impl RegulatoryRegistry {
    #[wasm_bindgen(constructor)]
    pub fn new(snapshots_json: Option<String>) -> JsResult<RegulatoryRegistry> {
        let local = snapshots_json
            .map(|text| Registry::from_json(&text))
            .transpose()
            .map_err(error)?;
        Ok(Self { local })
    }

    fn registry(&self) -> JsResult<&Registry> {
        match &self.local {
            Some(registry) => Ok(registry),
            None => Registry::japan().map_err(error),
        }
    }

    pub fn screen(&self, query_json: &str, law: &str, as_of: &str) -> JsResult {
        let result = self
            .registry()?
            .lookup(&identifier(query_json)?, self::law(law)?, &parse(as_of)?)
            .map_err(error)?;
        json(&result)
    }

    pub fn screen_code(&self, namespace: &str, value: &str, law: &str, as_of: &str) -> JsResult {
        let result = self
            .registry()?
            .lookup_code(namespace, value, self::law(law)?, &parse(as_of)?)
            .map_err(error)?;
        json(&result)
    }
}

/// Which structural definitions of PFAS a SMILES meets. A match does not say
/// that the substance is regulated.
#[wasm_bindgen]
pub fn pfas_screen_json(smiles: &str) -> JsResult {
    chemilva_regulatory::pfas_screen_json(smiles).map_err(error)
}
