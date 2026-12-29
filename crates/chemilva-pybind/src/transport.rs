use chemilva_transport::jp_road::check_json;
use pyo3::{exceptions::PyValueError, prelude::*};

#[pyfunction]
fn _transport_jp_road_json(load_json: &str) -> PyResult<String> {
    check_json(load_json).map_err(|e| PyValueError::new_err(e.to_string()))
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(_transport_jp_road_json, m)?)
}
