#![allow(clippy::useless_conversion)]
use ark_resolver_core::errors::uuid_processing::UuidProcessingError;
use ark_resolver_core::use_cases::ark_uuid_processor::ArkUuidProcessor;
use pyo3::{exceptions::PyValueError, pyfunction, PyResult};

fn convert_error(error: UuidProcessingError) -> pyo3::PyErr {
    PyValueError::new_err(error.to_string())
}

#[pyfunction]
pub fn add_check_digit_and_escape(uuid: String) -> PyResult<String> {
    ArkUuidProcessor::new()
        .add_check_digit_and_escape(&uuid)
        .map_err(convert_error)
}

#[pyfunction]
pub fn unescape_and_validate_uuid(ark_url: String, escaped_uuid: String) -> PyResult<String> {
    ArkUuidProcessor::new()
        .unescape_and_validate_uuid(&ark_url, &escaped_uuid)
        .map_err(convert_error)
}
