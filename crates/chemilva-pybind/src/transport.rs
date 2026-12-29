use chemilva_transport::{jp_air, jp_road::check_json, jp_ship, us49::answer_json};
use pyo3::{exceptions::PyValueError, prelude::*};

#[pyfunction]
fn _transport_jp_road_json(load_json: &str) -> PyResult<String> {
    check_json(load_json).map_err(|e| PyValueError::new_err(e.to_string()))
}

#[pyfunction]
fn _transport_us49_json(request_json: &str) -> PyResult<String> {
    answer_json(request_json).map_err(|e| PyValueError::new_err(e.to_string()))
}

#[pyfunction]
fn _transport_jp_air_json(request_json: &str) -> PyResult<String> {
    jp_air::answer_json(request_json).map_err(|e| PyValueError::new_err(e.to_string()))
}

#[pyfunction]
fn _transport_jp_ship_json(request_json: &str) -> PyResult<String> {
    jp_ship::answer_json(request_json).map_err(|e| PyValueError::new_err(e.to_string()))
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(_transport_jp_road_json, m)?)?;
    m.add_function(wrap_pyfunction!(_transport_jp_air_json, m)?)?;
    m.add_function(wrap_pyfunction!(_transport_jp_ship_json, m)?)?;
    m.add_function(wrap_pyfunction!(_transport_us49_json, m)?)
}
