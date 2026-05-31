use std::convert::Infallible;
use std::sync::Arc;

use http_body_util::combinators::BoxBody;
use http_body_util::{BodyExt, Full};
use hyper::body::{Bytes, Incoming};
use hyper::Request;
use hyper::Response;
use hyper_util::client::legacy::Client;
use hyper_util::client::legacy::connect::HttpConnector;
use hyper_util::rt::TokioExecutor;

use pswitch_core::provider::AuthType;
use pswitch_core::ProvidersConfig;

use crate::ProxyState;

/// Full-body type used for response construction.
type BoxedBody = BoxBody<Bytes, Infallible>;

/// Wrap a `Full<Bytes>` body into a `BoxBody<Bytes, Infallible>`.
fn full_body(bytes: Bytes) -> BoxedBody {
    Full::new(bytes).boxed()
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
    state: &Arc<ProxyState>,
    port: u16,
) -> Result<Response<BoxedBody>, hyper::Error> {
    // -- health check --------------------------------------------------------
    if req.uri().path() == "/pswitch-health" {
        let provider_name = state
            .bindings
            .by_port(port)
            .map(|(_, b)| b.provider.as_str())
            .unwrap_or("unknown");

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

    // -- resolve binding by port ---------------------------------------------
    let binding = match state.bindings.by_port(port) {
        Some((dir, b)) => (dir.clone(), b.clone()),
        None => {
            return Ok(error_response(
                502,
                "no binding found for port",
            ));
        }
    };
    let (dir, binding) = binding;
    let provider_name = &binding.provider;

    // -- resolve provider ----------------------------------------------------
    let provider = match state.providers.get(provider_name) {
        Ok(p) => p.clone(),
        Err(_) => {
            return Ok(error_response(
                502,
                &format!("provider \"{}\" not found", provider_name),
            ));
        }
    };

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
    let body_bytes = match body.collect().await {
        Ok(collected) => collected.to_bytes(),
        Err(e) => {
            tracing::error!(port, error = %e, "failed to read request body");
            return Err(e);
        }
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
        // Skip host and auth headers we will replace.
        if name_str == "host"
            || name_str == "authorization"
            || name_str == "x-api-key"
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
    let client: Client<HttpConnector, BoxedBody> =
        Client::builder(TokioExecutor::new()).build_http();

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

    let body_bytes: Bytes = match up_body.collect().await {
        Ok(collected) => collected.to_bytes(),
        Err(e) => {
            tracing::error!(port, error = %e, "failed to read upstream response body");
            return Err(e);
        }
    };

    let mut response = Response::builder().status(up_parts.status);
    let response_headers = response.headers_mut().expect("response builder headers");
    for (name, value) in up_parts.headers.iter() {
        response_headers.insert(name, value.clone());
    }

    Ok(response
        .body(full_body(body_bytes))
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
