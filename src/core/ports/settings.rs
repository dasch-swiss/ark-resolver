use async_trait::async_trait;
use regex::Regex;
use std::collections::HashMap;

use crate::domain::settings::{ArkConfig, ProjectConfig, SettingsRegistry};
use crate::errors::settings::SettingsResult;

#[async_trait]
pub trait ConfigurationProvider: Send + Sync {
    async fn load_registry(&self, registry_path: &str) -> SettingsResult<SettingsRegistry>;

    async fn load_config(&self, config_path: &str) -> SettingsResult<HashMap<String, String>>;
}

#[async_trait]
pub trait EnvironmentProvider: Send + Sync {
    async fn get_env_var(&self, key: &str) -> SettingsResult<Option<String>>;

    async fn get_env_var_or_default(&self, key: &str, default: &str) -> SettingsResult<String>;

    async fn build_ark_config(&self, registry_path: String) -> SettingsResult<ArkConfig>;
}

pub trait RegexProvider: Send + Sync {
    fn compile_resource_iri_regex(&self) -> SettingsResult<Regex>;

    fn compile_ark_path_regex(&self, ark_naan: &str) -> SettingsResult<Regex>;

    fn compile_v0_ark_path_regex(&self, ark_naan: &str) -> SettingsResult<Regex>;
}

#[async_trait]
pub trait SettingsRepository: Send + Sync {
    async fn cache_settings(
        &self,
        key: &str,
        settings: &crate::domain::settings::SettingsWithRegexes,
    ) -> SettingsResult<()>;

    async fn get_cached_settings(
        &self,
        key: &str,
    ) -> SettingsResult<Option<crate::domain::settings::SettingsWithRegexes>>;

    async fn clear_cache(&self) -> SettingsResult<()>;
}

#[async_trait]
pub trait FileSystemProvider: Send + Sync {
    async fn file_exists(&self, path: &str) -> SettingsResult<bool>;

    async fn read_file(&self, path: &str) -> SettingsResult<String>;

    async fn get_file_metadata(&self, path: &str) -> SettingsResult<HashMap<String, String>>;
}

pub trait SettingsValidator: Send + Sync {
    fn validate_ark_config(&self, config: &ArkConfig) -> SettingsResult<()>;

    fn validate_project_config(&self, config: &ProjectConfig) -> SettingsResult<()>;

    fn validate_registry(&self, registry: &SettingsRegistry) -> SettingsResult<()>;
}

pub trait SettingsTransformer: Send + Sync {
    fn transform_config_data(
        &self,
        raw_data: HashMap<String, serde_json::Value>,
    ) -> SettingsResult<HashMap<String, ProjectConfig>>;

    fn transform_ark_config(&self, config: &ArkConfig) -> HashMap<String, String>;

    fn merge_configurations(
        &self,
        defaults: &HashMap<String, String>,
        project: &HashMap<String, String>,
    ) -> HashMap<String, String>;
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub struct MockConfigurationProvider {
        pub registry_data: HashMap<String, serde_json::Value>,
        pub config_data: HashMap<String, String>,
    }

    #[async_trait]
    impl ConfigurationProvider for MockConfigurationProvider {
        async fn load_registry(&self, _registry_path: &str) -> SettingsResult<SettingsRegistry> {
            let projects = HashMap::new();
            let mut defaults = HashMap::new();
            defaults.insert("DefaultKey".to_string(), "DefaultValue".to_string());

            Ok(SettingsRegistry::new(projects, defaults))
        }

        async fn load_config(&self, _config_path: &str) -> SettingsResult<HashMap<String, String>> {
            Ok(self.config_data.clone())
        }
    }

    pub struct MockEnvironmentProvider {
        pub env_vars: HashMap<String, String>,
    }

    #[async_trait]
    impl EnvironmentProvider for MockEnvironmentProvider {
        async fn get_env_var(&self, key: &str) -> SettingsResult<Option<String>> {
            Ok(self.env_vars.get(key).cloned())
        }

        async fn get_env_var_or_default(&self, key: &str, default: &str) -> SettingsResult<String> {
            Ok(self
                .env_vars
                .get(key)
                .unwrap_or(&default.to_string())
                .clone())
        }

        async fn build_ark_config(&self, registry_path: String) -> SettingsResult<ArkConfig> {
            Ok(ArkConfig::new(
                self.get_env_var_or_default("ARK_EXTERNAL_HOST", "ark.example.org")
                    .await?,
                self.get_env_var_or_default("ARK_INTERNAL_HOST", "0.0.0.0")
                    .await?,
                self.get_env_var_or_default("ARK_INTERNAL_PORT", "3336")
                    .await?,
                self.get_env_var_or_default("ARK_NAAN", "00000").await?,
                self.get_env_var_or_default("ARK_HTTPS_PROXY", "true")
                    .await?,
                registry_path,
                self.get_env_var_or_default("ARK_GITHUB_SECRET", "").await?,
            ))
        }
    }

    pub struct MockRegexProvider;

    impl RegexProvider for MockRegexProvider {
        fn compile_resource_iri_regex(&self) -> SettingsResult<Regex> {
            Ok(Regex::new(r"^http://rdfh\.ch/([^/]+)/(.+)$").unwrap())
        }

        fn compile_ark_path_regex(&self, _ark_naan: &str) -> SettingsResult<Regex> {
            Ok(Regex::new(r"^ark:/00000/(\d)/([^/]+)(?:/([^/]+))?(?:/([^/]+))?$").unwrap())
        }

        fn compile_v0_ark_path_regex(&self, _ark_naan: &str) -> SettingsResult<Regex> {
            Ok(Regex::new(r"^ark:/00000/([^/]+)/([^/]+)(?:/([^/]+))?$").unwrap())
        }
    }

    #[tokio::test]
    async fn test_configuration_provider_trait() {
        let provider = MockConfigurationProvider {
            registry_data: HashMap::new(),
            config_data: HashMap::new(),
        };

        let registry = provider.load_registry("test.ini").await.unwrap();
        assert!(registry.projects.is_empty());

        let config = provider.load_config("test.ini").await.unwrap();
        assert!(config.is_empty());
    }

    #[tokio::test]
    async fn test_environment_provider_trait() {
        let mut env_vars = HashMap::new();
        env_vars.insert("TEST_VAR".to_string(), "test_value".to_string());

        let provider = MockEnvironmentProvider { env_vars };

        let value = provider.get_env_var("TEST_VAR").await.unwrap();
        assert_eq!(value, Some("test_value".to_string()));

        let default_value = provider
            .get_env_var_or_default("MISSING_VAR", "default")
            .await
            .unwrap();
        assert_eq!(default_value, "default");
    }

    #[test]
    fn test_regex_provider_trait() {
        let provider = MockRegexProvider;

        let resource_regex = provider.compile_resource_iri_regex().unwrap();
        assert!(resource_regex.is_match("http://rdfh.ch/0001/test"));

        let ark_regex = provider.compile_ark_path_regex("00000").unwrap();
        assert!(ark_regex.is_match("ark:/00000/1/0001"));

        let v0_regex = provider.compile_v0_ark_path_regex("00000").unwrap();
        assert!(v0_regex.is_match("ark:/00000/project/resource"));
    }
}
