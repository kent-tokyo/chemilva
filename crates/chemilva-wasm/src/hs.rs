use crate::{JsResult, error, json, parse};
use chemilva_hs::{Direction, Estimator, Product, Table};
use wasm_bindgen::prelude::*;

/// Japan's import tariff (`import`) or export statistical schedule (`export`)
/// for chapters 28, 29 and 38.
#[wasm_bindgen]
pub struct HsTable {
    inner: Table,
}

#[wasm_bindgen]
impl HsTable {
    #[wasm_bindgen(constructor)]
    pub fn new(direction: &str) -> JsResult<HsTable> {
        let direction = match direction {
            "import" => Direction::Import,
            "export" => Direction::Export,
            _ => return Err(error("direction must be 'import' or 'export'")),
        };
        let inner = Table::japan(direction).map_err(error)?;
        Ok(Self { inner })
    }

    /// A chapter, heading, subheading or nine-digit code, such as `2914.11`.
    pub fn lookup(&self, code: &str, as_of: &str) -> JsResult {
        json(&self.inner.lookup(&parse(code)?, &parse(as_of)?))
    }

    /// Search descriptions in Japanese or English.
    pub fn search(&self, text: &str, as_of: &str, limit: usize) -> JsResult {
        let result = self
            .inner
            .search(text, &parse(as_of)?, limit)
            .map_err(error)?;
        json(&result)
    }

    /// Propose candidates for a product described in JSON; not a ruling.
    pub fn suggest(&self, product_json: &str) -> JsResult {
        let product: Product = serde_json::from_str(product_json).map_err(error)?;
        let estimator = Estimator::new(self.inner.clone()).map_err(error)?;
        json(&estimator.suggest(&product).map_err(error)?)
    }
}
