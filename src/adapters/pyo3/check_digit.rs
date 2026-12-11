#![allow(clippy::useless_conversion)]
use ark_resolver_core::errors::check_digit::CheckDigitError;
use ark_resolver_core::use_cases::check_digit_validator::CheckDigitValidator;
use pyo3::{exceptions::PyValueError, pyfunction, PyResult};

fn convert_error(error: CheckDigitError) -> pyo3::PyErr {
    PyValueError::new_err(error.to_string())
}

#[pyfunction]
pub fn is_valid(code: &str) -> PyResult<bool> {
    CheckDigitValidator::new()
        .is_valid(code)
        .map_err(convert_error)
}

#[pyfunction]
pub fn calculate_check_digit(code: &str) -> PyResult<String> {
    CheckDigitValidator::new()
        .calculate_check_digit(code)
        .map(|c| c.to_string())
        .map_err(convert_error)
}

#[pyfunction]
pub fn calculate_modulus(code: &str, includes_check_digit: bool) -> PyResult<i32> {
    CheckDigitValidator::new()
        .calculate_modulus(code, includes_check_digit)
        .map(|v| v as i32)
        .map_err(convert_error)
}

#[pyfunction]
pub fn weighted_value(char_value: i32, right_pos: i32) -> i32 {
    CheckDigitValidator::new().weighted_value(char_value as usize, right_pos as usize) as i32
}

#[pyfunction]
pub fn to_int(ch: char) -> PyResult<i32> {
    CheckDigitValidator::new()
        .to_int(ch)
        .map(|v| v as i32)
        .map_err(convert_error)
}

#[pyfunction]
pub fn to_check_digit(char_value: i32) -> PyResult<String> {
    CheckDigitValidator::new()
        .to_check_digit(char_value)
        .map(|c| c.to_string())
        .map_err(convert_error)
}
