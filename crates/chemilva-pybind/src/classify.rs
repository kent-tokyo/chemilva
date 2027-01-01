use chemilva_classify::{RuleBook, classify_explained_json, classify_json};
use pyo3::{exceptions::PyValueError, prelude::*};

#[pyfunction]
#[pyo3(signature = (mixture_json, rule_book, explain = false))]
fn _classify_json(mixture_json: &str, rule_book: &str, explain: bool) -> PyResult<String> {
    let book = match rule_book {
        "clp" => RuleBook::Clp,
        "jis" => RuleBook::Jis,
        _ => {
            return Err(PyValueError::new_err(
                "unknown rule book; use 'clp' or 'jis'",
            ));
        }
    };
    let run = if explain {
        classify_explained_json
    } else {
        classify_json
    };
    run(mixture_json, book).map_err(|e| PyValueError::new_err(e.to_string()))
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(_classify_json, m)?)
}
