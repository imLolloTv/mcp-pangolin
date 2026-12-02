//! Streamable HTTP MCP transport and healthcheck server

use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context, Result};
use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use rmcp::transport::streamable_http_server::{
    session::local::LocalSessionManager, StreamableHttpServerConfig, StreamableHttpService,
};
use serde_json::json;
use tokio::net::TcpListener;
use tokio_util::sync::CancellationToken;
use tracing::{info, warn};

use crate::service::PangolinService;

/// Configuration for the Streamable HTTP MCP server
#[derive(Clone)]
pub struct HttpServerConfig {
    /// Listen address (e.g., 127.0.0.1 or 0.0.0.0)
    pub host: String,
    /// Listen port (e.g., 8080)
    pub port: u16,
    /// MCP endpoint path (e.g., /mcp)
    pub endpoint: String,
    /// Optional Bearer token required for MCP requests (internal server-to-server auth)
    pub auth_token: Option<String>,
    /// Enable stateful MCP session management (Mcp-Session-Id)
    pub stateful: bool,
}

impl std::fmt::Debug for HttpServerConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HttpServerConfig")
            .field("host", &self.host)
            .field("port", &self.port)
            .field("endpoint", &self.endpoint)
            .field(
                "auth_token",
                &self.auth_token.as_ref().map(|_| "[REDACTED]"),
            )
            .field("stateful", &self.stateful)
            .finish()
    }
}

/// Normalize an HTTP endpoint path so it starts with `/` and has no trailing `/` (except `/`).
pub fn normalize_endpoint(endpoint: &str) -> String {
    let trimmed = endpoint.trim();
    if trimmed.is_empty() || trimmed == "/" {
        return "/mcp".to_string();
    }
    let with_leading = if trimmed.starts_with('/') {
        trimmed.to_string()
    } else {
        format!("/{trimmed}")
    };
    let normalized = with_leading.trim_end_matches('/');
    if normalized.is_empty() {
        "/mcp".to_string()
    } else {
        normalized.to_string()
    }
}

/// Constant-time equality comparison to avoid timing leaks on Bearer tokens.
fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff: u8 = 0;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

fn extract_bearer_token(req: &Request<Body>) -> Option<&str> {
    let header_val = req.headers().get(header::AUTHORIZATION)?.to_str().ok()?;
    let trimmed = header_val.trim();
    let (scheme, token) = trimmed.split_once(' ')?;
    if scheme.eq_ignore_ascii_case("bearer") {
        let token = token.trim();
        if !token.is_empty() {
            return Some(token);
        }
    }
    None
}

async fn bearer_auth_middleware(
    expected_token: Arc<String>,
    req: Request<Body>,
    next: Next,
) -> Response {
    match extract_bearer_token(&req) {
        Some(provided) if constant_time_eq(provided.as_bytes(), expected_token.as_bytes()) => {
            next.run(req).await
        }
        _ => {
            warn!(
                method = %req.method(),
                path = %req.uri().path(),
                "Rejected unauthorized MCP HTTP request"
            );
            (
                StatusCode::UNAUTHORIZED,
                [
                    (header::WWW_AUTHENTICATE, "Bearer"),
                    (header::CACHE_CONTROL, "no-store"),
                ],
                Json(json!({
                    "jsonrpc": "2.0",
                    "error": {
                        "code": -32001,
                        "message": "Unauthorized: invalid or missing Bearer token"
                    },
                    "id": null
                })),
            )
                .into_response()
        }
    }
}

async fn health_handler() -> impl IntoResponse {
    (
        StatusCode::OK,
        [(header::CACHE_CONTROL, "no-store")],
        Json(json!({
            "status": "ok",
            "service": "mcp-pangolin",
            "version": env!("CARGO_PKG_VERSION"),
        })),
    )
}

/// Build the Axum router exposing `/health` and the configured MCP Streamable HTTP endpoint.
pub fn build_router(
    service: PangolinService,
    config: &HttpServerConfig,
    cancellation_token: CancellationToken,
) -> Router {
    let endpoint = normalize_endpoint(&config.endpoint);
    let session_manager = Arc::new(LocalSessionManager::default());
    let server_config = StreamableHttpServerConfig {
        sse_keep_alive: Some(Duration::from_secs(15)),
        stateful_mode: config.stateful,
        cancellation_token,
    };

    let mcp_service =
        StreamableHttpService::new(move || Ok(service.clone()), session_manager, server_config);

    let mut mcp_router = Router::new().nest_service(&endpoint, mcp_service);

    if let Some(token) = config.auth_token.as_deref().filter(|t| !t.is_empty()) {
        let expected = Arc::new(token.to_string());
        mcp_router = mcp_router.layer(middleware::from_fn(move |req, next| {
            let expected = Arc::clone(&expected);
            bearer_auth_middleware(expected, req, next)
        }));
    }

    Router::new()
        .route("/health", get(health_handler))
        .merge(mcp_router)
}

/// Start the Streamable HTTP MCP server and wait until SIGINT/SIGTERM for graceful shutdown.
pub async fn serve_http(service: PangolinService, config: HttpServerConfig) -> Result<()> {
    let endpoint = normalize_endpoint(&config.endpoint);
    let addr = format!("{}:{}", config.host, config.port);
    let listener = TcpListener::bind(&addr)
        .await
        .with_context(|| format!("Failed to bind HTTP server on {addr}"))?;

    let auth_enabled = config
        .auth_token
        .as_deref()
        .is_some_and(|t| !t.trim().is_empty());

    if auth_enabled {
        info!("MCP HTTP Bearer authentication is ENABLED");
    } else {
        warn!(
            "MCP_AUTH_TOKEN is not set; MCP HTTP endpoint is unauthenticated. \
             Set MCP_AUTH_TOKEN for defense-in-depth even on private Docker networks."
        );
    }

    let ct = CancellationToken::new();
    let router = build_router(service, &config, ct.clone());

    info!(
        "Starting Streamable HTTP MCP server on http://{addr}{endpoint} (health: http://{addr}/health, stateful: {})",
        config.stateful
    );

    let shutdown_ct = ct.clone();
    axum::serve(listener, router)
        .with_graceful_shutdown(async move {
            wait_for_shutdown_signal().await;
            info!("Shutdown signal received, terminating active MCP sessions...");
            shutdown_ct.cancel();
        })
        .await
        .context("Streamable HTTP MCP server failed")?;

    info!("Streamable HTTP MCP server stopped cleanly");
    Ok(())
}

/// Perform a local HTTP healthcheck against `http://127.0.0.1:<port>/health`.
/// Used by Docker HEALTHCHECK without requiring curl/wget in the runtime image.
pub async fn run_healthcheck(port: u16) -> Result<()> {
    let url = format!("http://127.0.0.1:{port}/health");
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(3))
        .build()
        .context("Failed to build healthcheck HTTP client")?;

    let resp = client
        .get(&url)
        .send()
        .await
        .with_context(|| format!("Healthcheck request to {url} failed"))?;

    if !resp.status().is_success() {
        anyhow::bail!("Healthcheck returned HTTP {}", resp.status());
    }

    Ok(())
}

/// Wait for SIGINT (Ctrl-C) or SIGTERM (Docker/systemd stop).
pub async fn wait_for_shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };

    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut sigterm) => {
                sigterm.recv().await;
            }
            Err(_) => std::future::pending::<()>().await,
        }
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_normalize_endpoint() {
        assert_eq!(normalize_endpoint("/mcp"), "/mcp");
        assert_eq!(normalize_endpoint("mcp"), "/mcp");
        assert_eq!(normalize_endpoint("/mcp/"), "/mcp");
        assert_eq!(normalize_endpoint("/v1/mcp/"), "/v1/mcp");
        assert_eq!(normalize_endpoint(""), "/mcp");
        assert_eq!(normalize_endpoint("/"), "/mcp");
    }

    #[test]
    fn test_constant_time_eq() {
        assert!(constant_time_eq(b"secret-token", b"secret-token"));
        assert!(!constant_time_eq(b"secret-token", b"secret-tokeN"));
        assert!(!constant_time_eq(b"short", b"longer"));
    }
}
