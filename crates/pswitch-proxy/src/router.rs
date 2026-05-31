use http_body_util::combinators::BoxBody;
use http_body_util::{BodyExt, Full};
use hyper::body::{Bytes, Incoming};
use hyper::Request;
use hyper::Response;
use hyper_util::client::legacy::Client;
use hyper_util::rt::TokioExecutor;

use pswitch_core::provider::AuthType;
use pswitch_core::ProvidersConfig;

use crate::SharedState;

/// Error type used for boxed response bodies.
/// Using `String` allows both infallible bodies (Full<Bytes>) and streaming
/// bodies (from the upstream hyper response) to coexist under the same type.
type BoxError = Box<dyn std::error::Error + Send + Sync>;

/// Full-body type used for response construction.
type BoxedBody = BoxBody<Bytes, BoxError>;

/// Wrap a `Full<Bytes>` body into a `BoxBody<Bytes, BoxError>`.
fn full_body(bytes: Bytes) -> BoxedBody {
    Full::new(bytes)
        .map_err(|e| match e {})
        .boxed()
}

/// Handle a single incoming HTTP request.
///
/// 1. Health-check path `/pswitch-health` returns JSON status.
/// 2. Looks up the binding by the local port the request arrived on.
/// 3. Resolves the provider for that binding.
/// 4. Builds an upstream URL and replaces auth headers.
/// 5. Forwards the request and streams the response back.
pub async fn handle_request(
    req: Request<Incoming>,
    state: &SharedState,
    port: u16,
) -> Result<Response<BoxedBody>, hyper::Error> {
    // -- lock state, extract what we need, release ---------------------------
    let binding_info;
    let provider;
    {
        let guard = state.lock().unwrap_or_else(|e| e.into_inner());

        // -- health check (fast path) ---------------------------------------
        if req.uri().path() == "/pswitch-health" {
            let provider_name = guard
                .bindings
                .by_port(port)
                .map(|(_, b)| b.provider.as_str())
                .unwrap_or("unknown")
                .to_string();

            let body = serde_json::json!({
                "status": "ok",
                "provider": provider_name,
                "port": port,
            });
            let body = serde_json::to_string(&body).unwrap_or_default();
            return Ok(Response::builder()
                .status(200)
                .header("content-type", "application/json")
                .body(full_body(Bytes::from(body)))
                .expect("building health response"));
        }

        // -- resolve binding by port -----------------------------------------
        binding_info = match guard.bindings.by_port(port) {
            Some((dir, b)) => Some((dir.clone(), b.clone())),
            None => {
                return Ok(error_response(
                    502,
                    "no binding found for port",
                ));
            }
        };
        let provider_name = binding_info.as_ref().unwrap().1.provider.clone();

        // -- resolve provider ------------------------------------------------
        provider = match guard.providers.get(&provider_name) {
            Ok(p) => Some(p.clone()),
            Err(_) => {
                return Ok(error_response(
                    502,
                    &format!("provider \"{}\" not found", provider_name),
                ));
            }
        };
    }

    let (dir, binding) = binding_info.unwrap();
    let provider_name = &binding.provider;
    let provider = provider.unwrap();

    // -- build upstream URL --------------------------------------------------
    let base_url = provider.base_url.trim_end_matches('/').to_string();
    let path_and_query = req
        .uri()
        .path_and_query()
        .map(|pq| pq.as_str())
        .unwrap_or("/");
    let upstream_url = format!("{}{}", base_url, path_and_query);

    tracing::debug!(
        dir = %dir,
        provider = %provider_name,
        port,
        upstream = %upstream_url,
        "forwarding request",
    );

    // -- collect incoming body -----------------------------------------------
    let (parts, body) = req.into_parts();
    let raw_body_bytes = match body.collect().await {
        Ok(collected) => collected.to_bytes(),
        Err(e) => {
            tracing::error!(port, error = %e, "failed to read request body");
            return Err(e);
        }
    };

    // -- apply model mapping if configured -----------------------------------
    let body_bytes: Bytes = if let Some(ref model_map) = provider.model_map {
        if let Ok(mut body_json) = serde_json::from_slice::<serde_json::Value>(&raw_body_bytes) {
            if let Some(model) = body_json.get("model").and_then(|m| m.as_str()) {
                if let Some(mapped) = model_map.get(model) {
                    tracing::debug!(original = %model, mapped = %mapped, "model mapping applied");
                    body_json["model"] = serde_json::Value::String(mapped.to_string());
                    match serde_json::to_vec(&body_json) {
                        Ok(vec) => vec.into(),
                        Err(_) => raw_body_bytes.clone(),
                    }
                } else {
                    raw_body_bytes.clone()
                }
            } else {
                raw_body_bytes.clone()
            }
        } else {
            raw_body_bytes.clone()
        }
    } else {
        raw_body_bytes.clone()
    };

    // -- build upstream request ----------------------------------------------
    let mut upstream_req = Request::builder()
        .method(parts.method.clone())
        .uri(&upstream_url)
        .body(full_body(body_bytes))
        .expect("building upstream request");

    let headers = upstream_req.headers_mut();
    for (name, value) in parts.headers.iter() {
        let name_str = name.as_str();
        // Skip hop-by-hop headers and headers we will replace.
        if name_str == "host"
            || name_str == "authorization"
            || name_str == "x-api-key"
            || name_str == "content-length"
            || name_str == "transfer-encoding"
        {
            continue;
        }
        headers.insert(name, value.clone());
    }

    // Inject auth headers based on provider's auth_type.
    let auth_type = provider.auth_type.as_ref().unwrap_or(&AuthType::Bearer);
    let api_key = ProvidersConfig::resolve_api_key(&provider);

    match auth_type {
        AuthType::Bearer => {
            if let Some(key) = api_key {
                headers.insert(
                    "authorization",
                    format!("Bearer {}", key).parse().expect("valid header value"),
                );
            }
        }
        AuthType::ApiKey => {
            if let Some(key) = api_key {
                headers.insert(
                    "x-api-key",
                    key.parse().expect("valid header value"),
                );
            }
        }
        AuthType::None | AuthType::AwsSigv4 => {
            // Skip auth injection for now.
        }
    }

    // Apply any extra custom headers from the provider config.
    if let Some(ref extra) = provider.headers {
        for (name, value) in extra {
            if let Ok(header_name) = name.parse::<hyper::header::HeaderName>() {
                headers.insert(header_name, value.parse().expect("valid header value"));
            }
        }
    }

    // -- forward to upstream -------------------------------------------------
    let https = hyper_tls::HttpsConnector::new();
    let client: Client<hyper_tls::HttpsConnector<hyper_util::client::legacy::connect::HttpConnector>, BoxedBody> =
        Client::builder(TokioExecutor::new()).build(https);

    let resp = match client.request(upstream_req).await {
        Ok(resp) => resp,
        Err(e) => {
            tracing::error!(port, upstream = %upstream_url, error = %e, "upstream request failed");
            return Ok(error_response(
                502,
                &format!("upstream error: {}", e),
            ));
        }
    };

    // -- stream response back ------------------------------------------------
    let (up_parts, up_body) = resp.into_parts();

    // Stream the response body directly to the client without buffering.
    // The upstream body is already a streaming Body — we box it as-is.
    let streamed_body: BoxedBody = up_body
        .map_err(|e| -> BoxError { Box::new(e) })
        .boxed();

    let mut response = Response::builder().status(up_parts.status);
    let response_headers = response.headers_mut().expect("response builder headers");
    for (name, value) in up_parts.headers.iter() {
        response_headers.insert(name, value.clone());
    }

    Ok(response
        .body(streamed_body)
        .expect("building proxy response"))
}

/// Build a simple JSON error response.
fn error_response(status: u16, message: &str) -> Response<BoxedBody> {
    let body = serde_json::json!({
        "error": message,
    });
    let body = serde_json::to_string(&body).unwrap_or_default();
    Response::builder()
        .status(status)
        .header("content-type", "application/json")
        .body(full_body(Bytes::from(body)))
        .expect("building error response")
}
