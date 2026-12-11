// Copyright © 2015 - 2025 Swiss National Data and Service Center for the Humanities and/or DaSCH Service Platform contributors.
// SPDX-License-Identifier: Apache-2.0

#![allow(unexpected_cfgs)]
#![allow(clippy::useless_conversion)]

use crate::adapters::pyo3::settings::ArkUrlSettings;
use ark_resolver_core::domain::ark_url_info::ArkUrlInfo as RustArkUrlInfo;
use ark_resolver_core::errors::ark_url_info::ArkUrlInfoError;
use ark_resolver_core::ports::ark_url_info::{
    ArkUrlParsingPort, ConfigurationPort, TemplatePort, UuidGenerationPort,
};
use ark_resolver_core::use_cases::ark_url_info_processor::ArkUrlInfoProcessor;
use base64::prelude::*;
use pyo3::prelude::*;
use std::collections::HashMap;
use uuid::Uuid;

pyo3::import_exception!(ark_resolver.ark_url, ArkUrlException);

#[pyclass(name = "ArkUrlInfo", from_py_object)]
#[derive(Debug, Clone)]
pub struct PyArkUrlInfo {
    inner: RustArkUrlInfo,
    settings: ArkUrlSettings,
}

#[pymethods]
impl PyArkUrlInfo {
    #[new]
    fn new(settings: ArkUrlSettings, ark_id: String) -> PyResult<Self> {
        let parser = ArkUrlParsingAdapter::new(&settings);
        let config = ConfigurationAdapter::new(&settings);
        let template = TemplateAdapter;
        let uuid_generator = UuidGenerationAdapter;

        let processor = ArkUrlInfoProcessor::new(parser, config, template, uuid_generator);

        let ark_info = processor
            .parse_ark_id(&ark_id)
            .map_err(|e| PyErr::new::<ArkUrlException, _>(e.to_string()))?;

        Ok(Self {
            inner: ark_info,
            settings,
        })
    }

    fn get_timestamp(&self) -> Option<String> {
        self.inner.get_timestamp()
    }

    fn to_redirect_url(&self) -> PyResult<String> {
        let parser = ArkUrlParsingAdapter::new(&self.settings);
        let config = ConfigurationAdapter::new(&self.settings);
        let template = TemplateAdapter;
        let uuid_generator = UuidGenerationAdapter;

        let processor = ArkUrlInfoProcessor::new(parser, config, template, uuid_generator);

        processor
            .generate_redirect_url(&self.inner)
            .map_err(|e| PyErr::new::<ArkUrlException, _>(e.to_string()))
    }

    fn to_resource_iri(&self) -> PyResult<String> {
        let parser = ArkUrlParsingAdapter::new(&self.settings);
        let config = ConfigurationAdapter::new(&self.settings);
        let template = TemplateAdapter;
        let uuid_generator = UuidGenerationAdapter;

        let processor = ArkUrlInfoProcessor::new(parser, config, template, uuid_generator);

        processor
            .generate_resource_iri(&self.inner)
            .map_err(|e| PyErr::new::<ArkUrlException, _>(e.to_string()))
    }

    fn to_dsp_redirect_url(&self) -> PyResult<String> {
        let parser = ArkUrlParsingAdapter::new(&self.settings);
        let config = ConfigurationAdapter::new(&self.settings);
        let template = TemplateAdapter;
        let uuid_generator = UuidGenerationAdapter;

        let processor = ArkUrlInfoProcessor::new(parser, config, template, uuid_generator);

        processor
            .generate_dsp_redirect_url(&self.inner)
            .map_err(|e| PyErr::new::<ArkUrlException, _>(e.to_string()))
    }

    fn template_dict(&self) -> PyResult<HashMap<String, String>> {
        Ok(self.inner.to_template_dict())
    }

    #[getter]
    fn url_version(&self) -> u8 {
        self.inner.url_version
    }

    #[getter]
    fn project_id(&self) -> Option<String> {
        self.inner.project_id.clone()
    }

    #[getter]
    fn resource_id(&self) -> Option<String> {
        self.inner.resource_id.clone()
    }

    #[getter]
    fn value_id(&self) -> Option<String> {
        self.inner.value_id.clone()
    }
}

struct ArkUrlParsingAdapter<'a> {
    settings: &'a ArkUrlSettings,
}

impl<'a> ArkUrlParsingAdapter<'a> {
    fn new(settings: &'a ArkUrlSettings) -> Self {
        Self { settings }
    }
}

impl ArkUrlParsingPort for ArkUrlParsingAdapter<'_> {
    fn parse_ark_v1(
        &self,
        ark_id: &str,
    ) -> Option<(
        u32,
        Option<String>,
        Option<String>,
        Option<String>,
        Option<String>,
    )> {
        self.settings.match_ark_path(ark_id).map(|matches| {
            let url_version = matches.0.and_then(|v| v.parse::<u32>().ok()).unwrap_or(1);
            let project_id = matches.1;
            let resource_id = matches.2;
            let value_id = matches.3;
            let timestamp = matches.4;

            (url_version, project_id, resource_id, value_id, timestamp)
        })
    }

    fn parse_ark_v0(&self, ark_id: &str) -> Option<(String, String, Option<String>)> {
        self.settings.match_v0_ark_path(ark_id).map(|matches| {
            let project_id = matches.0.unwrap_or_default();
            let resource_id = matches.1.unwrap_or_default();
            let timestamp = matches.2;

            (project_id, resource_id, timestamp)
        })
    }

    fn unescape_and_validate_uuid(
        &self,
        ark_url: &str,
        escaped_uuid: &str,
    ) -> Result<String, ArkUrlInfoError> {
        crate::adapters::pyo3::uuid_processing::unescape_and_validate_uuid(
            ark_url.to_string(),
            escaped_uuid.to_string(),
        )
        .map_err(|e| ArkUrlInfoError::uuid_processing_failed(e.to_string()))
    }
}

struct ConfigurationAdapter<'a> {
    settings: &'a ArkUrlSettings,
}

impl<'a> ConfigurationAdapter<'a> {
    fn new(settings: &'a ArkUrlSettings) -> Self {
        Self { settings }
    }
}

impl ConfigurationPort for ConfigurationAdapter<'_> {
    fn get_dsp_ark_version(&self) -> u32 {
        self.settings.dsp_ark_version.into()
    }

    fn is_version_0_allowed(&self, project_id: &str) -> Result<bool, ArkUrlInfoError> {
        self.settings
            .get_project_config(project_id)
            .ok_or_else(|| ArkUrlInfoError::configuration_error("Project configuration not found"))
            .and_then(|config| {
                config
                    .get_boolean("AllowVersion0")
                    .map_err(|e| ArkUrlInfoError::configuration_error(e.to_string()))
            })
    }

    fn get_top_level_redirect_url(&self) -> String {
        self.settings
            .default_config
            .get("TopLevelObjectUrl")
            .cloned()
            .unwrap_or_default()
    }

    fn get_project_template(
        &self,
        project_id: &str,
        template_name: &str,
    ) -> Result<String, ArkUrlInfoError> {
        self.settings
            .get_project_config(project_id)
            .and_then(|config| config.get(template_name).cloned())
            .ok_or_else(|| ArkUrlInfoError::template_not_found(template_name))
    }

    fn get_project_host(&self, project_id: &str) -> Result<String, ArkUrlInfoError> {
        self.settings
            .get_project_config(project_id)
            .and_then(|config| config.get("ProjectHost").cloned())
            .or_else(|| self.settings.default_config.get("ProjectHost").cloned())
            .ok_or_else(|| ArkUrlInfoError::configuration_error("Project host not found"))
    }
}

struct TemplateAdapter;

impl TemplatePort for TemplateAdapter {
    fn substitute(
        &self,
        template: &str,
        values: &HashMap<String, String>,
    ) -> Result<String, ArkUrlInfoError> {
        let mut result = template.to_string();

        for (key, value) in values {
            let placeholder = format!("${{{key}}}");
            result = result.replace(&placeholder, value);
        }

        for (key, value) in values {
            let placeholder = format!("${key}");
            result = result.replace(&placeholder, value);
        }

        Ok(result)
    }

    fn url_encode(&self, input: &str) -> Result<String, ArkUrlInfoError> {
        Ok(urlencoding::encode(input).to_string())
    }
}

struct UuidGenerationAdapter;

impl UuidGenerationPort for UuidGenerationAdapter {
    fn generate_v5_uuid(&self, input: &str) -> Result<String, ArkUrlInfoError> {
        let namespace = Uuid::parse_str("cace8b00-717e-50d5-bcb9-486f39d733a2")
            .map_err(|e| ArkUrlInfoError::uuid_processing_failed(e.to_string()))?;

        let uuid = Uuid::new_v5(&namespace, input.as_bytes());
        let uuid_bytes = uuid.as_bytes();

        let base64_encoded = base64::prelude::BASE64_URL_SAFE_NO_PAD.encode(uuid_bytes);

        Ok(base64_encoded)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_template_adapter() {
        let adapter = TemplateAdapter;
        let mut values = HashMap::new();
        values.insert("host".to_string(), "example.com".to_string());
        values.insert("project_id".to_string(), "0001".to_string());

        let result = adapter.substitute("https://${host}/project/${project_id}", &values);
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), "https://example.com/project/0001");
    }

    #[test]
    fn test_url_encoding() {
        let adapter = TemplateAdapter;
        let result = adapter.url_encode("hello world");
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), "hello%20world");
    }

    #[test]
    fn test_uuid_generation() {
        let adapter = UuidGenerationAdapter;
        let result = adapter.generate_v5_uuid("test-input");
        assert!(result.is_ok());

        let uuid_str = result.unwrap();
        assert!(!uuid_str.is_empty());
        assert!(!uuid_str.contains("="));
    }
}
