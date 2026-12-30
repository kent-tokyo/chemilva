use chemilva_ghs::{Catalog, Identifier};
use pyo3::{exceptions::PyValueError, prelude::*};

#[pyclass(name = "_GhsCatalog", frozen, skip_from_py_object)]
struct PyGhsCatalog {
    local: Catalog,
}

fn error(e: impl std::fmt::Display) -> PyErr {
    PyValueError::new_err(e.to_string())
}

impl PyGhsCatalog {
    fn catalog(&self) -> PyResult<&Catalog> {
        Ok(&self.local)
    }
}

#[pymethods]
impl PyGhsCatalog {
    #[new]
    #[pyo3(signature = (datasets_json=None))]
    fn new(datasets_json: Option<&str>) -> PyResult<Self> {
        let local = datasets_json
            .map(Catalog::from_json)
            .transpose()
            .map_err(error)?
            .unwrap_or_default();
        let c = Self { local };
        c.catalog()?;
        Ok(c)
    }

    fn lookup(&self, query_json: &str, jurisdiction: &str, as_of: &str) -> PyResult<String> {
        let q: Identifier = serde_json::from_str(query_json).map_err(error)?;
        let day = as_of.parse().map_err(error)?;
        let result = self
            .catalog()?
            .lookup(&q, jurisdiction, &day)
            .map_err(error)?;
        serde_json::to_string(&result).map_err(error)
    }

    fn lookup_many(&self, queries_json: &str, jurisdiction: &str, as_of: &str) -> PyResult<String> {
        let queries: Vec<serde_json::Value> = serde_json::from_str(queries_json).map_err(error)?;
        let day = as_of.parse().map_err(error)?;
        let c = self.catalog()?;
        let results: Vec<_> = queries
            .into_iter()
            .map(|q| {
                match serde_json::from_value::<Identifier>(q)
                    .map_err(|e| e.to_string())
                    .and_then(|q| c.lookup(&q, jurisdiction, &day).map_err(|e| e.to_string()))
                {
                    Ok(r) => serde_json::json!({"result":r}),
                    Err(e) => serde_json::json!({"error":e}),
                }
            })
            .collect();
        serde_json::to_string(&results).map_err(error)
    }
}

#[pyfunction]
fn _endpoint_label(key: &str, lang: &str) -> PyResult<Option<&'static str>> {
    let lang = lang
        .parse()
        .map_err(|e: chemilva_ghs::Error| pyo3::exceptions::PyValueError::new_err(e.to_string()))?;
    Ok(chemilva_ghs::endpoint_label(key, lang))
}

#[pyfunction]
fn _statement(code: &str, lang: &str) -> PyResult<Option<&'static str>> {
    chemilva_ghs::statement(code, lang).map_err(error)
}

#[pyfunction]
fn _signal_word(signal: &str, lang: &str) -> PyResult<Option<&'static str>> {
    let signal = signal.parse().map_err(error)?;
    chemilva_ghs::signal_word(signal, lang).map_err(error)
}

#[pyfunction]
fn _sds_heading(number: &str, lang: &str) -> PyResult<Option<&'static str>> {
    chemilva_ghs::sds_heading(number, lang).map_err(error)
}

#[pyfunction]
fn _detect_sds_language(text: &str) -> Option<&'static str> {
    chemilva_ghs::detect_sds_language(text)
}

#[pyfunction]
fn _detect_language(text: &str) -> PyResult<String> {
    serde_json::to_string(&chemilva_ghs::detect_language(text)).map_err(error)
}

#[pyfunction]
fn _check_sds_headings(text: &str, lang: &str) -> PyResult<String> {
    let check = chemilva_ghs::check_sds_headings(text, lang).map_err(error)?;
    serde_json::to_string(&check).map_err(error)
}

#[pyfunction]
fn _statement_source(lang: &str) -> PyResult<String> {
    let source = chemilva_ghs::statement_source(lang).map_err(error)?;
    serde_json::to_string(&source).map_err(error)
}

#[pyfunction]
fn _statement_languages(code: &str) -> Vec<&'static str> {
    chemilva_ghs::statement_languages(code)
}

#[pyfunction]
fn _label_elements(request_json: &str) -> PyResult<String> {
    chemilva_ghs::label_json(request_json).map_err(error)
}

#[pyfunction]
fn _check_label(request_json: &str) -> PyResult<String> {
    chemilva_ghs::check_label_json(request_json).map_err(error)
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(_endpoint_label, m)?)?;
    m.add_function(wrap_pyfunction!(_statement, m)?)?;
    m.add_function(wrap_pyfunction!(_signal_word, m)?)?;
    m.add_function(wrap_pyfunction!(_sds_heading, m)?)?;
    m.add_function(wrap_pyfunction!(_detect_sds_language, m)?)?;
    m.add_function(wrap_pyfunction!(_detect_language, m)?)?;
    m.add_function(wrap_pyfunction!(_check_sds_headings, m)?)?;
    m.add_function(wrap_pyfunction!(_statement_source, m)?)?;
    m.add_function(wrap_pyfunction!(_statement_languages, m)?)?;
    m.add_function(wrap_pyfunction!(_label_elements, m)?)?;
    m.add_function(wrap_pyfunction!(_check_label, m)?)?;
    m.add_class::<PyGhsCatalog>()
}
