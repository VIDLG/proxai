use super::*;
use crate::AppState;
use crate::protocol::{ProviderProtocol, RequestProtocol};
use std::fs;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

static CONFIG_PATH_COUNTER: AtomicU64 = AtomicU64::new(0);

#[test]
fn loads_config_file_with_providers_and_routes() {
    let path = unique_config_path();
    fs::write(
        &path,
        r#"
[proxies.local]
url = "http://127.0.0.1:7897"

[server]
host = "0.0.0.0"
port = 19090
max_request_body_bytes = 123456
max_concurrent_requests = 17

[mcp]
host = "127.0.0.1"
port = 19091

[routing.default_provider_names]
openai_responses = "openai_default"
openai_chat_completions = "openai_default"
anthropic_messages = "anthropic_default"

[[routing.routes]]
name = "gpt_responses"
match_kind = "glob"
model_pattern = "gpt-*"
provider = "openai_default"
upstream_model = "gpt-5.4"

[[routing.routes]]
name = "claude_responses"
match_kind = "exact"
request_protocol = "openai_responses"
model_pattern = "claude-sonnet"
provider = "anthropic_default"
upstream_model = "claude-sonnet-4-5-20250929"

[providers.openai_default]
protocol = "openai_responses"
base_url = "http://upstream.example:8080"
api_key = "replace-with-your-api-key"
proxy = "local"
read_idle_timeout_secs = 42

[providers.anthropic_default]
protocol = "anthropic_messages"
base_url = "https://api.anthropic.com"
api_key = "anthropic-secret"
proxy = "local"
compatibility = "compatible"
read_idle_timeout_secs = 55

[tool_calls]
timeout_secs = 120

[logging]
level = "debug"
output_format = "json"
use_color = false

[logging.duration_thresholds]
warn_ms = 2500
error_ms = 9000

[error_responses]
format = "json"

[capture]
inbound_request_enabled = true
provider_request_enabled = false
upstream_response_enabled = false
outbound_response_enabled = false
"#,
    )
    .unwrap();

    let config = AppConfig::load(path.clone()).unwrap();
    assert_eq!(
        config.proxies["local"].url.as_str(),
        "http://127.0.0.1:7897/"
    );
    assert_eq!(
        config.proxies["local"].no_proxy,
        ["localhost", "127.0.0.0/8", "::1"]
    );
    assert_eq!(config.server.host, "0.0.0.0".parse::<IpAddr>().unwrap());
    assert_eq!(config.server.port, 19090);
    assert_eq!(config.server.max_request_body_bytes, 123456);
    assert_eq!(config.server.max_concurrent_requests, 17);
    assert_eq!(config.mcp.host, "127.0.0.1".parse::<IpAddr>().unwrap());
    assert_eq!(config.mcp.port, 19091);
    assert_eq!(
        config.routing.default_provider_names.openai_responses,
        "openai_default"
    );
    assert_eq!(config.routing.routes.len(), 2);
    assert_eq!(
        config.routing.routes[0].name.as_deref(),
        Some("gpt_responses")
    );
    assert_eq!(config.routing.routes[0].request_protocol, None);
    assert_eq!(
        config.routing.routes[1].request_protocol,
        Some(RequestProtocol::OpenaiResponses)
    );
    assert_eq!(config.routing.routes[1].model_pattern, "claude-sonnet");
    assert_eq!(
        config.providers["openai_default"].base_url.as_str(),
        "http://upstream.example:8080/"
    );
    assert_eq!(
        config.providers["openai_default"].api_key,
        "replace-with-your-api-key"
    );
    assert_eq!(
        config.providers["openai_default"].proxy.as_deref(),
        Some("local")
    );
    assert_eq!(
        config.providers["openai_default"].read_idle_timeout,
        Duration::from_secs(42)
    );
    assert_eq!(
        config.providers["anthropic_default"].protocol,
        ProviderProtocol::AnthropicMessages
    );
    assert_eq!(
        config.providers["anthropic_default"].compatibility,
        ProviderCompatibility::Compatible
    );
    assert_eq!(config.logging.level, LogLevel::Debug);
    assert_eq!(config.logging.output_format, LogOutputFormat::Json);
    assert!(!config.logging.use_color);
    assert_eq!(config.logging.duration_thresholds.warn_ms, 2500);
    assert_eq!(config.logging.duration_thresholds.error_ms, 9000);
    assert_eq!(config.error_responses.format, ErrorResponseFormat::Json);
    assert_eq!(config.tool_calls.timeout, Duration::from_secs(120));
    assert!(config.capture.inbound_request_enabled);
    assert!(!config.capture.provider_request_enabled);
    assert!(!config.capture.upstream_response_enabled);
    assert!(!config.capture.outbound_response_enabled);

    fs::remove_file(path).unwrap();
}

#[test]
fn omitted_proxy_registry_and_provider_reference_default_to_disabled() {
    let path = unique_config_path();
    fs::write(
        &path,
        r#"
[providers.openai]
protocol = "openai_responses"
base_url = "https://api.openai.com"
api_key = "test-key"
read_idle_timeout_secs = 120
"#,
    )
    .unwrap();

    let config = AppConfig::load(path.clone()).unwrap();

    assert!(config.proxies.is_empty());
    assert!(config.providers["openai"].proxy.is_none());

    fs::remove_file(path).unwrap();
}

#[test]
fn rejects_empty_named_proxy_no_proxy_rule() {
    let path = unique_config_path();
    fs::write(
        &path,
        r#"
[proxies.local]
url = "http://127.0.0.1:7897"
no_proxy = [""]
"#,
    )
    .unwrap();

    let error = AppConfig::load(path.clone()).unwrap_err().to_string();

    assert!(error.contains("proxies.local.no_proxy entries must be non-empty strings"));

    fs::remove_file(path).unwrap();
}

#[test]
fn loads_multiple_named_proxies_and_provider_assignments() {
    let path = unique_config_path();
    fs::write(
        &path,
        r#"
[proxies.local]
url = "http://127.0.0.1:7897"

[proxies.corporate]
url = "http://proxy.example:8080"
no_proxy = [".internal.example"]

[routing.default_provider_names]
openai_responses = "openai"
openai_chat_completions = "openai"
anthropic_messages = "anthropic"

[providers.openai]
protocol = "openai_responses"
base_url = "https://api.openai.com"
api_key = "openai-key"
proxy = "local"
read_idle_timeout_secs = 120

[providers.anthropic]
protocol = "anthropic_messages"
base_url = "https://api.anthropic.com"
api_key = "anthropic-key"
proxy = "corporate"
read_idle_timeout_secs = 120
"#,
    )
    .unwrap();

    let config = AppConfig::load(path.clone()).unwrap();

    assert_eq!(config.proxies.len(), 2);
    assert_eq!(config.providers["openai"].proxy.as_deref(), Some("local"));
    assert_eq!(
        config.providers["anthropic"].proxy.as_deref(),
        Some("corporate")
    );
    assert_eq!(config.proxies["corporate"].no_proxy, [".internal.example"]);

    AppState::new_with_proxies(config.routing, config.providers, config.proxies)
        .expect("multiple named proxies should build runtime state");

    fs::remove_file(path).unwrap();
}

#[test]
fn rejects_provider_reference_to_missing_proxy() {
    let path = unique_config_path();
    fs::write(
        &path,
        r#"
[providers.openai]
protocol = "openai_responses"
base_url = "https://api.openai.com"
api_key = "test-key"
proxy = "missing"
read_idle_timeout_secs = 120
"#,
    )
    .unwrap();

    let error = AppConfig::load(path.clone()).unwrap_err().to_string();

    assert!(error.contains("providers.openai.proxy references missing proxy `missing`"));

    fs::remove_file(path).unwrap();
}

#[test]
fn rejects_duplicate_route_names() {
    let path = unique_config_path();
    fs::write(
        &path,
        r#"
[[routing.routes]]
name = "dupe"
model_pattern = "gpt-*"
provider = "openai_default"

[[routing.routes]]
name = "dupe"
model_pattern = "claude-*"
provider = "anthropic_default"

[providers.openai_default]
protocol = "openai_responses"
base_url = "http://upstream.example:8080"
api_key = "replace-with-your-api-key"
read_idle_timeout_secs = 42

[providers.anthropic_default]
protocol = "anthropic_messages"
base_url = "https://api.anthropic.com"
api_key = "anthropic-secret"
read_idle_timeout_secs = 55
"#,
    )
    .unwrap();

    let error = AppConfig::load(path.clone()).unwrap_err().to_string();

    assert!(error.contains("routing.routes[1].name duplicates route name `dupe`"));

    fs::remove_file(path).unwrap();
}

#[test]
fn rejects_provider_names_that_collide_after_normalization() {
    let path = unique_config_path();
    fs::write(
        &path,
        r#"
[providers.OpenAI]
protocol = "openai_responses"
base_url = "http://upstream.example:8080"
api_key = "first"
read_idle_timeout_secs = 42

[providers.openai]
protocol = "openai_responses"
base_url = "http://upstream.example:8081"
api_key = "second"
read_idle_timeout_secs = 42
"#,
    )
    .unwrap();

    let error = AppConfig::load(path.clone()).unwrap_err().to_string();

    assert!(error.contains("duplicates normalized provider name `openai`"));

    fs::remove_file(path).unwrap();
}

#[test]
fn rejects_empty_provider_api_key() {
    let path = unique_config_path();
    fs::write(
        &path,
        r#"
[providers.openai_default]
protocol = "openai_responses"
base_url = "http://upstream.example:8080"
api_key = ""
read_idle_timeout_secs = 42
"#,
    )
    .unwrap();

    let error = AppConfig::load(path.clone()).unwrap_err().to_string();

    assert!(error.contains("providers.openai_default.api_key must be a non-empty string"));

    fs::remove_file(path).unwrap();
}

#[test]
fn bundled_example_config_builds_runtime_for_all_default_protocols() {
    let path = unique_config_path();
    fs::write(&path, include_str!("../config.example.toml")).unwrap();

    let config = AppConfig::load(path.clone()).unwrap();
    assert_eq!(
        config
            .providers
            .get(&config.routing.default_provider_names.openai_responses)
            .map(|provider| provider.protocol),
        Some(ProviderProtocol::OpenaiResponses)
    );
    assert_eq!(
        config
            .providers
            .get(
                &config
                    .routing
                    .default_provider_names
                    .openai_chat_completions,
            )
            .map(|provider| provider.protocol),
        Some(ProviderProtocol::OpenaiChatCompletions)
    );
    assert_eq!(
        config
            .providers
            .get(&config.routing.default_provider_names.anthropic_messages)
            .map(|provider| provider.protocol),
        Some(ProviderProtocol::AnthropicMessages)
    );

    assert_eq!(
        config.proxies["local"].url.as_str(),
        "http://127.0.0.1:7897/"
    );
    assert_eq!(
        config.proxies["local"].no_proxy,
        ["localhost", "127.0.0.0/8", "::1"]
    );

    AppState::new_with_proxies(config.routing, config.providers, config.proxies)
        .expect("bundled example config should build runtime state");

    fs::remove_file(path).unwrap();
}

#[test]
fn parse_errors_include_config_path_and_recovery_hint() {
    let path = unique_config_path();
    fs::write(
        &path,
        r#"
[logging]
duration_green_ms = 5000
"#,
    )
    .unwrap();

    let error = AppConfig::load(path.clone()).unwrap_err().to_string();

    assert!(error.contains(&path.display().to_string()));
    assert!(error.contains("config.example.toml"));
    assert!(error.contains("regenerate defaults"));

    fs::remove_file(path).unwrap();
}

fn unique_config_path() -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    // `SystemTime` resolves to microseconds on macOS, so parallel tests can land on
    // the same nanosecond and overwrite each other's config file mid-load. The
    // counter keeps each test's temp path unique regardless of clock resolution.
    let counter = CONFIG_PATH_COUNTER.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "proxai-config-{}-{nanos}-{counter}.toml",
        std::process::id()
    ))
}
