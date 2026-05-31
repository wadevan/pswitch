//! Integration tests for the pswitch proxy router.
//!
//! These tests construct a [`ProxyState`] in memory and use real TCP
//! round-trips through the proxy handler, with `wiremock` for the upstream
//! mock server.

use std::convert::Infallible;
use std::sync::{Arc, Mutex};

use http_body_util::combinators::BoxBody;
use http_body_util::{BodyExt, Full};
use hyper::body::Bytes;
use pswitch_core::provider::{AuthType, Provider, ProviderType, ProvidersConfig};
use pswitch_core::{AppConfig, Binding, BindingsConfig, Tool};
use pswitch_proxy::{ProxyState, SharedState};
use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// Build a `BoxBody<Bytes, Infallible>` from a byte slice.
#[allow(dead_code)]
fn boxed_body(data: impl Into<Bytes>) -> BoxBody<Bytes, Infallible> {
    Full::new(data.into()).boxed()
}

/// Build a `ProxyState` with a single provider and a single binding for the
/// given port.
fn make_state_with_provider(port: u16, provider: Provider) -> SharedState {
    let mut providers = ProvidersConfig::default();
    providers
        .add("test-provider".to_string(), provider)
        .unwrap();

    let mut bindings = BindingsConfig::default();
    bindings.binding.insert(
        "/tmp/test-project".to_string(),
        Binding {
            provider: "test-provider".to_string(),
            tool: Tool::Claude,
            port: Some(port),
        },
    );

    Arc::new(Mutex::new(ProxyState {
        providers,
        bindings,
        config: AppConfig::default(),
    }))
}

/// Build a `ProxyState` where the binding points to a nonexistent provider.
fn make_state_with_missing_provider(port: u16) -> SharedState {
    let providers = ProvidersConfig::default(); // empty — no providers

    let mut bindings = BindingsConfig::default();
    bindings.binding.insert(
        "/tmp/test-project".to_string(),
        Binding {
            provider: "nonexistent-provider".to_string(),
            tool: Tool::Claude,
            port: Some(port),
        },
    );

    Arc::new(Mutex::new(ProxyState {
        providers,
        bindings,
        config: AppConfig::default(),
    }))
}

fn sample_bearer_provider(base_url: &str) -> Provider {
    Provider {
        provider_type: ProviderType::Anthropic,
        base_url: base_url.to_string(),
        api_key: Some("sk-secret-provider-key".to_string()),
        api_key_env: None,
        auth_type: Some(AuthType::Bearer),
        default_model: None,
        headers: None,
        aws_profile: None,
        aws_region: None,
        model_map: None,
    }
}

#[allow(dead_code)]
fn sample_apikey_provider(base_url: &str) -> Provider {
    Provider {
        provider_type: ProviderType::OpenaiChat,
        base_url: base_url.to_string(),
        api_key: Some("provider-api-key-123".to_string()),
        api_key_env: None,
        auth_type: Some(AuthType::ApiKey),
        default_model: None,
        headers: None,
        aws_profile: None,
        aws_region: None,
        model_map: None,
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[tokio::test]
async fn test_health_endpoint() {
    let port: u16 = 18001;

    // Use a real TCP round-trip since handle_request expects Request<Incoming>
    // which can only be produced by a real hyper connection.
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let local_addr = listener.local_addr().unwrap();

    let state = make_state_with_provider(port, sample_bearer_provider("http://unused"));
    let server_state = Arc::clone(&state);
    let server_port = port;

    let server_handle = tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        let io = hyper_util::rt::TokioIo::new(stream);
        let state = server_state;
        let port = server_port;
        hyper::server::conn::http1::Builder::new()
            .serve_connection(
                io,
                hyper::service::service_fn(move |req| {
                    let state = Arc::clone(&state);
                    async move { pswitch_proxy::router::handle_request(req, &state, port).await }
                }),
            )
            .await
            .unwrap();
    });

    let client = reqwest::Client::new();
    let resp = client
        .get(format!("http://{}/pswitch-health", local_addr))
        .send()
        .await
        .unwrap();

    assert_eq!(resp.status().as_u16(), 200);

    let body: serde_json::Value = resp.json().await.unwrap();
    assert_eq!(body["status"], "ok");
    assert_eq!(body["provider"], "test-provider");
    assert_eq!(body["port"], port);

    server_handle.abort();
}

#[tokio::test]
async fn test_proxy_forwards_to_upstream() {
    let mock_server = MockServer::start().await;
    let port: u16 = 18002;

    Mock::given(method("POST"))
        .and(path("/v1/messages"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(serde_json::json!({"id": "msg_test", "content": "hello"})),
        )
        .mount(&mock_server)
        .await;

    let state = make_state_with_provider(port, sample_bearer_provider(&mock_server.uri()));

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let local_addr = listener.local_addr().unwrap();

    let server_state = Arc::clone(&state);
    let server_port = port;

    let server_handle = tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        let io = hyper_util::rt::TokioIo::new(stream);
        let state = server_state;
        let port = server_port;
        hyper::server::conn::http1::Builder::new()
            .serve_connection(
                io,
                hyper::service::service_fn(move |req| {
                    let state = Arc::clone(&state);
                    async move { pswitch_proxy::router::handle_request(req, &state, port).await }
                }),
            )
            .await
            .unwrap();
    });

    let client = reqwest::Client::new();
    let resp = client
        .post(format!("http://{}/v1/messages", local_addr))
        .json(&serde_json::json!({"model": "claude-3", "prompt": "hi"}))
        .send()
        .await
        .unwrap();

    assert_eq!(resp.status().as_u16(), 200);
    let body: serde_json::Value = resp.json().await.unwrap();
    assert_eq!(body["id"], "msg_test");
    assert_eq!(body["content"], "hello");

    server_handle.abort();
}

#[tokio::test]
async fn test_proxy_replaces_auth_headers() {
    let mock_server = MockServer::start().await;
    let port: u16 = 18003;

    // Use a scoped mock so we can inspect received requests.
    let guard = Mock::given(method("POST"))
        .and(path("/v1/chat/completions"))
        .and(header("authorization", "Bearer sk-secret-provider-key"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({"ok": true})))
        .mount_as_scoped(&mock_server)
        .await;

    let state = make_state_with_provider(port, sample_bearer_provider(&mock_server.uri()));

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let local_addr = listener.local_addr().unwrap();

    let server_state = Arc::clone(&state);
    let server_port = port;

    let server_handle = tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        let io = hyper_util::rt::TokioIo::new(stream);
        let state = server_state;
        let port = server_port;
        hyper::server::conn::http1::Builder::new()
            .serve_connection(
                io,
                hyper::service::service_fn(move |req| {
                    let state = Arc::clone(&state);
                    async move { pswitch_proxy::router::handle_request(req, &state, port).await }
                }),
            )
            .await
            .unwrap();
    });

    // Client sends a *different* Authorization header.
    let client = reqwest::Client::new();
    let resp = client
        .post(format!("http://{}/v1/chat/completions", local_addr))
        .header("authorization", "Bearer wrong-client-key")
        .json(&serde_json::json!({"prompt": "test"}))
        .send()
        .await
        .unwrap();

    assert_eq!(resp.status().as_u16(), 200);

    // Verify the upstream received the provider's key (the mock matched).
    let received = guard.received_requests().await;
    assert_eq!(received.len(), 1);

    // Double-check: the authorization header on the received request
    // should be the provider's key, not the client's.
    let auth_header = received[0]
        .headers
        .get("authorization")
        .unwrap()
        .to_str()
        .unwrap();
    assert_eq!(auth_header, "Bearer sk-secret-provider-key");

    server_handle.abort();
}

#[tokio::test]
async fn test_proxy_returns_502_for_unknown_provider() {
    let port: u16 = 18004;
    let state = make_state_with_missing_provider(port);

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let local_addr = listener.local_addr().unwrap();

    let server_state = Arc::clone(&state);
    let server_port = port;

    let server_handle = tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        let io = hyper_util::rt::TokioIo::new(stream);
        let state = server_state;
        let port = server_port;
        hyper::server::conn::http1::Builder::new()
            .serve_connection(
                io,
                hyper::service::service_fn(move |req| {
                    let state = Arc::clone(&state);
                    async move { pswitch_proxy::router::handle_request(req, &state, port).await }
                }),
            )
            .await
            .unwrap();
    });

    let client = reqwest::Client::new();
    let resp = client
        .post(format!("http://{}/v1/messages", local_addr))
        .json(&serde_json::json!({"prompt": "test"}))
        .send()
        .await
        .unwrap();

    assert_eq!(resp.status().as_u16(), 502);
    let body: serde_json::Value = resp.json().await.unwrap();
    assert!(body["error"].as_str().unwrap().contains("not found"));

    server_handle.abort();
}
