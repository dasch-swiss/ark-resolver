import os

import pytest
from ark_resolver._rust import load_settings as load_settings_rust

from ark_resolver.ark import load_settings as load_settings_python


class TestHttpRegistryRust:
    def test_rust_loads_github_registry_url(self):
        github_url = "https://raw.githubusercontent.com/dasch-swiss/ark-resolver-data/master/data/dasch_ark_registry_staging.ini"

        os.environ["ARK_REGISTRY"] = github_url

        try:
            rust_settings = load_settings_rust()

            assert rust_settings is not None
            assert hasattr(rust_settings, "default_config")
            assert hasattr(rust_settings, "ark_config")

            assert len(rust_settings.default_config) > 0

        except OSError as e:
            pytest.fail(f"Rust failed to load GitHub registry URL: {e}")

        finally:
            if "ARK_REGISTRY" in os.environ:
                del os.environ["ARK_REGISTRY"]

    def test_rust_vs_python_github_registry_parity(self):
        github_url = "https://raw.githubusercontent.com/dasch-swiss/ark-resolver-data/master/data/dasch_ark_registry_staging.ini"

        os.environ["ARK_REGISTRY"] = github_url

        try:
            rust_settings = load_settings_rust()
            python_settings = load_settings_python()

            python_top_config_dict = dict(python_settings.top_config.items())

            ark_env_keys = {"arkexternalhost", "arkinternalhost", "arkinternalport", "arknaan", "arkhttpsproxy", "arkgithubsecret"}

            python_default_ini_config = {k: v for k, v in python_top_config_dict.items() if k not in ark_env_keys}

            rust_default_config_lower = {k.lower(): v for k, v in rust_settings.default_config.items()}

            assert rust_default_config_lower == python_default_ini_config

            rust_ark_keys = ["ArkExternalHost", "ArkInternalHost", "ArkInternalPort", "ArkNaan", "ArkHttpsProxy"]
            rust_ark_config = {k: rust_settings.ark_config.get(k) for k in rust_ark_keys}
            python_ark_config = {k: python_settings.top_config.get(k.lower()) for k in rust_ark_keys}

            rust_github_secret = rust_settings.ark_config.get("ArkGitHubSecret") or rust_settings.ark_config.get("ArkGithubSecret")
            python_github_secret = python_settings.top_config.get("arkgithubsecret")

            if rust_github_secret is not None:
                rust_ark_config["ArkGitHubSecret"] = rust_github_secret
            if python_github_secret is not None:
                python_ark_config["ArkGitHubSecret"] = python_github_secret

            rust_ark_config = {k: v for k, v in rust_ark_config.items() if v is not None}
            python_ark_config = {k: v for k, v in python_ark_config.items() if v is not None}

            rust_ark_config_lower = {k.lower(): v for k, v in rust_ark_config.items()}
            python_ark_config_lower = {k.lower(): v for k, v in python_ark_config.items()}

            assert rust_ark_config_lower == python_ark_config_lower

        except OSError as e:
            pytest.fail(f"Parity test failed: {e}")

        finally:
            if "ARK_REGISTRY" in os.environ:
                del os.environ["ARK_REGISTRY"]

    def test_rust_handles_local_and_http_urls(self):
        local_registry = "tests/ark-registry.ini"
        os.environ["ARK_REGISTRY"] = local_registry

        try:
            rust_settings_local = load_settings_rust()
            assert rust_settings_local is not None
        finally:
            if "ARK_REGISTRY" in os.environ:
                del os.environ["ARK_REGISTRY"]

        github_url = "https://raw.githubusercontent.com/dasch-swiss/ark-resolver-data/master/data/dasch_ark_registry_staging.ini"
        os.environ["ARK_REGISTRY"] = github_url

        try:
            rust_settings_http = load_settings_rust()
            assert rust_settings_http is not None

            assert len(rust_settings_local.default_config) > 0
            assert len(rust_settings_http.default_config) > 0

        finally:
            if "ARK_REGISTRY" in os.environ:
                del os.environ["ARK_REGISTRY"]

    def test_rust_http_error_handling(self):
        bad_url = "https://raw.githubusercontent.com/nonexistent/repo/master/data/nonexistent.ini"
        os.environ["ARK_REGISTRY"] = bad_url

        try:
            with pytest.raises(OSError, match=r"Registry file not found|Failed to fetch|HTTP request failed") as exc_info:
                load_settings_rust()

            error_msg = str(exc_info.value)
            assert "Registry file not found" in error_msg or "Failed to fetch" in error_msg or "HTTP request failed" in error_msg

        finally:
            if "ARK_REGISTRY" in os.environ:
                del os.environ["ARK_REGISTRY"]

    def test_rust_handles_non_http_urls(self):
        ftp_url = "ftp://example.com/registry.ini"
        os.environ["ARK_REGISTRY"] = ftp_url

        try:
            with pytest.raises(OSError, match="Registry file not found") as exc_info:
                load_settings_rust()

            assert "Registry file not found" in str(exc_info.value)

        finally:
            if "ARK_REGISTRY" in os.environ:
                del os.environ["ARK_REGISTRY"]
