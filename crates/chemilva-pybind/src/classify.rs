use chemilva_classify::{RuleBook, classify_json};
use pyo3::{exceptions::PyValueError, prelude::*};

#[pyfunction]
fn _classify_json(mixture_json: &str, rule_book: &str) -> PyResult<String> {
    let book = match rule_book {
        "clp" => RuleBook::Clp,
        "jis" => RuleBook::Jis,
        _ => {
            return Err(PyValueError::new_err(
                "unknown rule book; use 'clp' or 'jis'",
            ));
        }
    };
    classify_json(mixture_json, book).map_err(|e| PyValueError::new_err(e.to_string()))
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(_classify_json, m)?)
}
