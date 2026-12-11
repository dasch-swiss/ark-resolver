// Copyright © 2015 - 2025 Swiss National Data and Service Center for the Humanities and/or DaSCH Service Platform contributors.
// SPDX-License-Identifier: Apache-2.0

use crate::domain::ark_url_info::ArkUrlInfo;
use crate::errors::ark_url_info::ArkUrlInfoResult;
use std::collections::HashMap;

pub trait ArkUrlInfoPort {
    fn parse_ark_id(&self, ark_id: &str) -> ArkUrlInfoResult<ArkUrlInfo>;

    fn generate_redirect_url(&self, ark_info: &ArkUrlInfo) -> ArkUrlInfoResult<String>;

    fn generate_resource_iri(&self, ark_info: &ArkUrlInfo) -> ArkUrlInfoResult<String>;

    fn generate_dsp_redirect_url(&self, ark_info: &ArkUrlInfo) -> ArkUrlInfoResult<String>;
}

pub type ArkV1ParseResult = (
    u32,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
);

pub trait ArkUrlParsingPort {
    fn parse_ark_v1(&self, ark_id: &str) -> Option<ArkV1ParseResult>;

    fn parse_ark_v0(&self, ark_id: &str) -> Option<(String, String, Option<String>)>;

    fn unescape_and_validate_uuid(
        &self,
        ark_url: &str,
        escaped_uuid: &str,
    ) -> ArkUrlInfoResult<String>;
}

pub trait ConfigurationPort {
    fn get_dsp_ark_version(&self) -> u32;

    fn is_version_0_allowed(&self, project_id: &str) -> ArkUrlInfoResult<bool>;

    fn get_top_level_redirect_url(&self) -> String;

    fn get_project_template(
        &self,
        project_id: &str,
        template_name: &str,
    ) -> ArkUrlInfoResult<String>;

    fn get_project_host(&self, project_id: &str) -> ArkUrlInfoResult<String>;
}

pub trait TemplatePort {
    fn substitute(
        &self,
        template: &str,
        values: &HashMap<String, String>,
    ) -> ArkUrlInfoResult<String>;

    fn url_encode(&self, input: &str) -> ArkUrlInfoResult<String>;
}

pub trait UuidGenerationPort {
    fn generate_v5_uuid(&self, input: &str) -> ArkUrlInfoResult<String>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_trait_objects() {
        fn _test_ark_url_info_port(_port: &dyn ArkUrlInfoPort) {}
        fn _test_parsing_port(_port: &dyn ArkUrlParsingPort) {}
        fn _test_config_port(_port: &dyn ConfigurationPort) {}
        fn _test_template_port(_port: &dyn TemplatePort) {}
        fn _test_uuid_port(_port: &dyn UuidGenerationPort) {}
    }

    #[test]
    fn test_error_types() {
        use crate::errors::ark_url_info::ArkUrlInfoError;
        let error = ArkUrlInfoError::invalid_ark_id("test");
        assert!(error.to_string().contains("test"));
    }
}
