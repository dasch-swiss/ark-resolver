use async_trait::async_trait;
use reqwest::Proxy;
use std::collections::HashMap;
use std::env;
use std::error::Error as StdError;
use std::net::IpAddr;
use std::time::{Duration, Instant};
use tokio::net::lookup_host;
use tracing::{debug, error, info, instrument, warn};
use url::Url;

use crate::adapters::common::IniProcessor;
use ark_resolver_core::domain::settings::SettingsRegistry;
use ark_resolver_core::errors::settings::{SettingsError, SettingsResult};
use ark_resolver_core::ports::settings::ConfigurationProvider;

pub struct HttpConfigurationProvider {
    client: reqwest::Client,
}

impl HttpConfigurationProvider {
    pub fn new() -> Self {
        let connect_timeout_ms = env::var("ARK_RUST_HTTP_CONNECT_TIMEOUT_MS")
            .ok()
            .and_then(|s| s.parse::<u64>().ok())
            .unwrap_or(5_000);
        let total_timeout_ms = env::var("ARK_RUST_HTTP_TIMEOUT_MS")
            .ok()
            .and_then(|s| s.parse::<u64>().ok())
            .unwrap_or(10_000);

        let proxy_from_env = || -> Option<String> {
            let keys = [
                "ARK_OUTBOUND_PROXY",
                "HTTPS_PROXY",
                "https_proxy",
                "HTTP_PROXY",
                "http_proxy",
                "ALL_PROXY",
                "all_proxy",
            ];
            for key in keys {
                if let Ok(val) = env::var(key) {
                    if !val.trim().is_empty() {
                        return Some(val);
                    }
                }
            }
            None
        }();

        let mut builder = reqwest::Client::builder()
            .connect_timeout(Duration::from_millis(connect_timeout_ms))
            .timeout(Duration::from_millis(total_timeout_ms))
            .user_agent("ark-resolver/1.0 (Rust)")
            .redirect(reqwest::redirect::Policy::limited(10))
            .http1_only()
            .tcp_keepalive(Duration::from_secs(30))
            .pool_max_idle_per_host(0)
            .read_timeout(Duration::from_millis(total_timeout_ms / 2));

        if env::var("ARK_RUST_FORCE_IPV4").is_ok_and(|v| v.to_lowercase() == "true") {
            builder =
                builder.local_address(Some(std::net::IpAddr::V4(std::net::Ipv4Addr::UNSPECIFIED)));
        }

        if let Some(proxy_url) = proxy_from_env {
            if let Ok(p) = Proxy::all(&proxy_url) {
                builder = builder.proxy(p);
            }
        }

        let client = builder.build().expect("Failed to create HTTP client");

        Self { client }
    }

    pub fn is_http_url(path: &str) -> bool {
        path.starts_with("http://") || path.starts_with("https://")
    }

    #[instrument(skip(self), fields(url = %url))]
    async fn fetch_url_content(&self, url: &str) -> SettingsResult<String> {
        let start_time = Instant::now();

        info!("Starting HTTP request to {}", url);
        debug!(
            "HTTP client config: connect_timeout={}ms, total_timeout={}ms",
            env::var("ARK_RUST_HTTP_CONNECT_TIMEOUT_MS").unwrap_or_else(|_| "5000".to_string()),
            env::var("ARK_RUST_HTTP_TIMEOUT_MS").unwrap_or_else(|_| "10000".to_string())
        );

        let response_result = self.client.get(url).send().await;

        let response = match response_result {
            Ok(resp) => resp,
            Err(e) => {
                let elapsed = start_time.elapsed();
                error!(
                    duration_ms = elapsed.as_millis(),
                    error = %e,
                    "HTTP request failed"
                );

                let classification = if e.is_timeout() {
                    "timeout"
                } else if e.is_connect() {
                    "connect"
                } else if e.is_request() {
                    "request"
                } else if e.is_redirect() {
                    "redirect"
                } else if e.is_body() {
                    "body"
                } else if e.is_decode() {
                    "decode"
                } else {
                    "network"
                };

                let proxy_present = [
                    "ARK_OUTBOUND_PROXY",
                    "HTTPS_PROXY",
                    "https_proxy",
                    "HTTP_PROXY",
                    "http_proxy",
                    "ALL_PROXY",
                    "all_proxy",
                ]
                .iter()
                .any(|k| env::var(k).ok().filter(|v| !v.trim().is_empty()).is_some());

                let connect_timeout = env::var("ARK_RUST_HTTP_CONNECT_TIMEOUT_MS")
                    .ok()
                    .and_then(|s| s.parse::<u64>().ok())
                    .unwrap_or(5_000);
                let total_timeout = env::var("ARK_RUST_HTTP_TIMEOUT_MS")
                    .ok()
                    .and_then(|s| s.parse::<u64>().ok())
                    .unwrap_or(10_000);

                let diagnostics = NetworkDiagnostics::new_on_failure(url)
                    .await
                    .unwrap_or_else(|err| {
                        NetworkDiagnostics::minimal_with_error(
                            &format!("Diagnostic collection failed: {err}"),
                            url,
                        )
                    });

                let mut msg = create_detailed_error_message(ErrorContext {
                    url,
                    diagnostics: &diagnostics,
                    classification,
                    elapsed,
                    connect_timeout,
                    total_timeout,
                    error: &e,
                    proxy_present,
                });

                if let Some(src) = e.source() {
                    msg.push_str(&format!("; source: {src}"));
                }

                return Err(SettingsError::FileSystemError(msg));
            }
        };

        let final_url = response.url().to_string();
        let status = response.status();
        let elapsed_request = start_time.elapsed();

        debug!(
            "HTTP response received: {} {} in {:?}",
            status, final_url, elapsed_request
        );

        if !status.is_success() {
            let body_text = response
                .text()
                .await
                .unwrap_or_else(|_| "<unavailable>".to_string());
            let snippet = if body_text.len() > 256 {
                format!("{}…", &body_text[..256])
            } else {
                body_text
            };
            return Err(SettingsError::FileSystemError(format!(
                "HTTP request failed for '{final_url}': status {status}; body: {snippet}"
            )));
        }

        let content = response.text().await.map_err(|e| {
            SettingsError::FileSystemError(format!(
                "Failed to read response from '{final_url}': {e}"
            ))
        })?;

        let total_elapsed = start_time.elapsed();
        info!(
            duration_ms = total_elapsed.as_millis(),
            content_length = content.len(),
            final_url = %final_url,
            status = %status,
            "HTTP request completed successfully"
        );

        Ok(content)
    }
}

#[derive(Debug, Clone)]
struct NetworkDiagnostics {
    host: String,
    port: u16,
    scheme: String,
    dns_resolution_time: Duration,
    resolved_ips: Vec<IpAddr>,
    dns_success: bool,
    container_context: ContainerContext,
}

#[derive(Debug, Clone)]
struct ContainerContext {
    is_container: bool,
    hostname: Option<String>,
    relevant_env_vars: HashMap<String, String>,
}

impl NetworkDiagnostics {
    #[instrument(fields(url = %url))]
    async fn new_on_failure(url: &str) -> Result<Self, String> {
        let start_time = Instant::now();
        debug!("Starting diagnostic collection for failed request");

        let parsed = Url::parse(url).map_err(|e| format!("URL parse error: {e}"))?;
        let host = parsed.host_str().unwrap_or("unknown").to_string();
        let port = parsed.port_or_known_default().unwrap_or(80);
        let scheme = parsed.scheme().to_string();

        debug!("Attempting DNS resolution for {}:{}", host, port);
        let (resolved_ips, dns_success) = match lookup_host(&format!("{host}:{port}")).await {
            Ok(addrs) => {
                let ips: Vec<IpAddr> = addrs.map(|addr| addr.ip()).collect();
                debug!("DNS resolution successful: {} IPs found", ips.len());
                (ips, true)
            }
            Err(e) => {
                warn!("DNS resolution failed for {}:{}: {}", host, port, e);
                (Vec::new(), false)
            }
        };

        let dns_resolution_time = start_time.elapsed();
        debug!(
            host = %host,
            port = %port,
            dns_duration_ms = dns_resolution_time.as_millis(),
            dns_success = dns_success,
            resolved_ip_count = resolved_ips.len(),
            "DNS resolution completed"
        );

        let container_context = ContainerContext::detect();

        Ok(Self {
            host,
            port,
            scheme,
            dns_resolution_time,
            resolved_ips,
            dns_success,
            container_context,
        })
    }

    fn minimal_with_error(error_msg: &str, url: &str) -> Self {
        let parsed = Url::parse(url).unwrap_or_else(|_| Url::parse("https://unknown/").unwrap());
        let host = parsed.host_str().unwrap_or("unknown").to_string();
        let port = parsed.port_or_known_default().unwrap_or(80);
        let scheme = parsed.scheme().to_string();

        Self {
            host,
            port,
            scheme,
            dns_resolution_time: Duration::from_millis(0),
            resolved_ips: Vec::new(),
            dns_success: false,
            container_context: ContainerContext {
                is_container: false,
                hostname: None,
                relevant_env_vars: [("DIAGNOSTIC_ERROR".to_string(), error_msg.to_string())]
                    .into_iter()
                    .collect(),
            },
        }
    }
}

impl ContainerContext {
    fn detect() -> Self {
        let mut relevant_env_vars = HashMap::new();

        let container_indicators = [
            "CONTAINER",
            "DOCKER",
            "KUBERNETES_SERVICE_HOST",
            "K8S_NODE_NAME",
            "ARK_REGISTRY",
            "ARK_RUST_HTTP_CONNECT_TIMEOUT_MS",
            "ARK_RUST_HTTP_TIMEOUT_MS",
        ];

        for var in &container_indicators {
            if let Ok(val) = env::var(var) {
                relevant_env_vars.insert(var.to_string(), val);
            }
        }

        let is_container = std::fs::read_to_string("/proc/1/cgroup")
            .map(|content| content.contains("docker") || content.contains("containerd"))
            .unwrap_or(false)
            || env::var("CONTAINER").is_ok()
            || env::var("KUBERNETES_SERVICE_HOST").is_ok();

        let hostname = env::var("HOSTNAME").ok();

        Self {
            is_container,
            hostname,
            relevant_env_vars,
        }
    }
}

struct ErrorContext<'a> {
    url: &'a str,
    diagnostics: &'a NetworkDiagnostics,
    classification: &'a str,
    elapsed: Duration,
    connect_timeout: u64,
    total_timeout: u64,
    error: &'a reqwest::Error,
    proxy_present: bool,
}

fn create_detailed_error_message(ctx: ErrorContext) -> String {
    let mut parts = Vec::new();

    parts.push(format!("Failed to fetch URL '{}'", ctx.url));

    parts.push(format!(
        "host: {} port: {} scheme: {}",
        ctx.diagnostics.host, ctx.diagnostics.port, ctx.diagnostics.scheme
    ));

    if ctx.diagnostics.dns_success {
        let ips: Vec<String> = ctx
            .diagnostics
            .resolved_ips
            .iter()
            .map(|ip| ip.to_string())
            .collect();
        parts.push(format!(
            "dns: resolved in {:?} to [{}]",
            ctx.diagnostics.dns_resolution_time,
            ips.join(", ")
        ));
    } else {
        parts.push(format!(
            "dns: FAILED to resolve in {:?}",
            ctx.diagnostics.dns_resolution_time
        ));
    }

    parts.push(format!(
        "class: {classification} tls: rustls elapsed: {elapsed:?}",
        classification = ctx.classification,
        elapsed = ctx.elapsed
    ));

    parts.push(format!(
        "timeouts: connect={connect_timeout}ms total={total_timeout}ms",
        connect_timeout = ctx.connect_timeout,
        total_timeout = ctx.total_timeout
    ));

    if ctx.proxy_present {
        parts.push("proxy: detected".to_string());
    }

    if ctx.diagnostics.container_context.is_container {
        let mut container_info = vec!["container: true".to_string()];
        if let Some(hostname) = &ctx.diagnostics.container_context.hostname {
            container_info.push(format!("hostname: {hostname}"));
        }
        parts.push(container_info.join(" "));
    }

    if !ctx
        .diagnostics
        .container_context
        .relevant_env_vars
        .is_empty()
    {
        let env_info: Vec<String> = ctx
            .diagnostics
            .container_context
            .relevant_env_vars
            .iter()
            .map(|(k, v)| {
                let display_val = if v.len() > 50 {
                    format!("{}...", &v[..47])
                } else {
                    v.clone()
                };
                format!("{k}={display_val}")
            })
            .collect();
        parts.push(format!("env: [{}]", env_info.join(", ")));
    }

    format!("{}): {}", parts.join(" ("), ctx.error)
}

#[async_trait]
impl ConfigurationProvider for HttpConfigurationProvider {
    async fn load_registry(&self, registry_url: &str) -> SettingsResult<SettingsRegistry> {
        let content = self.fetch_url_content(registry_url).await?;
        let raw_data = IniProcessor::parse_ini_from_content(&content, registry_url)?;
        Ok(IniProcessor::create_settings_registry(&raw_data))
    }

    async fn load_config(&self, config_url: &str) -> SettingsResult<HashMap<String, String>> {
        let content = self.fetch_url_content(config_url).await?;
        let raw_data = IniProcessor::parse_ini_from_content(&content, config_url)?;
        Ok(IniProcessor::flatten_config_sections(&raw_data))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_http_url() {
        assert!(HttpConfigurationProvider::is_http_url("http://example.com"));
        assert!(HttpConfigurationProvider::is_http_url(
            "https://example.com"
        ));
        assert!(!HttpConfigurationProvider::is_http_url("/path/to/file"));
        assert!(!HttpConfigurationProvider::is_http_url("file://path"));
        assert!(!HttpConfigurationProvider::is_http_url("ftp://example.com"));
    }
}
