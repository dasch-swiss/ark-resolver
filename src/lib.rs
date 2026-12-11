#![allow(clippy::useless_conversion)]

use crate::adapters::pyo3::ark_url_formatter::ArkUrlFormatter;
use crate::adapters::pyo3::ark_url_info::PyArkUrlInfo;
use crate::adapters::pyo3::check_digit::{
    calculate_check_digit, calculate_modulus, is_valid, to_check_digit, to_int, weighted_value,
};
use crate::adapters::pyo3::settings::{load_settings, ArkUrlSettings};
use crate::adapters::pyo3::uuid_processing::{
    add_check_digit_and_escape as uuid_add_check_digit_and_escape,
    unescape_and_validate_uuid as uuid_unescape_and_validate_uuid,
};
use pyo3::prelude::*;
use pyo3::types::PyModule;

mod adapters;

#[pyfunction]
pub fn initialize_debug_tracing() -> PyResult<()> {
    use tracing_subscriber::{fmt, EnvFilter};

    static TRACING_INITIALIZED: std::sync::Once = std::sync::Once::new();

    let init_result = Ok(());
    TRACING_INITIALIZED.call_once(|| {
        let filter = EnvFilter::try_from_default_env()
            .or_else(|_| EnvFilter::try_new("ark_resolver=debug,reqwest=debug,hyper=debug"))
            .unwrap();

        match fmt::Subscriber::builder()
            .with_env_filter(filter)
            .with_target(true)
            .with_thread_ids(true)
            .with_level(true)
            .try_init()
        {
            Ok(()) => {
                tracing::info!("Debug tracing initialized - use RUST_LOG to control verbosity");
            }
            Err(e) => {
                tracing::debug!(
                    "Debug tracing initialization skipped - subscriber already active: {e}"
                );
            }
        }
    });

    init_result
}

#[cfg(feature = "pyo3")]
use crate::adapters::environment::env_logger::log_environment_variables_python;

#[cfg(feature = "pyo3")]
#[pyfunction]
pub fn log_environment_variables(py: Python<'_>) -> PyResult<()> {
    log_environment_variables_python(py)
}

#[pyfunction]
pub fn add_check_digit_and_escape(uuid: String) -> PyResult<String> {
    uuid_add_check_digit_and_escape(uuid)
}

#[pyfunction]
pub fn unescape_and_validate_uuid(ark_url: String, escaped_uuid: String) -> PyResult<String> {
    uuid_unescape_and_validate_uuid(ark_url, escaped_uuid)
}

#[pymodule]
fn _rust(_py: Python, m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(is_valid, m)?)?;
    m.add_function(wrap_pyfunction!(calculate_check_digit, m)?)?;
    m.add_function(wrap_pyfunction!(calculate_modulus, m)?)?;
    m.add_function(wrap_pyfunction!(weighted_value, m)?)?;
    m.add_function(wrap_pyfunction!(to_int, m)?)?;
    m.add_function(wrap_pyfunction!(to_check_digit, m)?)?;

    m.add_function(wrap_pyfunction!(add_check_digit_and_escape, m)?)?;
    m.add_function(wrap_pyfunction!(unescape_and_validate_uuid, m)?)?;
    m.add_function(wrap_pyfunction!(load_settings, m)?)?;
    m.add_function(wrap_pyfunction!(initialize_debug_tracing, m)?)?;
    #[cfg(feature = "pyo3")]
    m.add_function(wrap_pyfunction!(log_environment_variables, m)?)?;
    m.add_class::<ArkUrlSettings>()?;

    m.add_class::<ArkUrlFormatter>()?;

    m.add_class::<PyArkUrlInfo>()?;

    Ok(())
}
