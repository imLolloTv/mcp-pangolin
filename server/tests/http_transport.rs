//! Integration tests for the Streamable HTTP MCP transport

use axum::routing::get;
use axum::{Json, Router};
use mcp_pangolin::http::{build_router, HttpServerConfig};
use mcp_pangolin::pangolin_client::PangolinClient;
use mcp_pangolin::service::PangolinService;
use mcp_pangolin::swagger::SwaggerSpec;
use serde_json::{json, Value};
use tokio::net::TcpListener;
use tokio_util::sync::CancellationToken;

fn test_openapi_spec() -> SwaggerSpec {
    let raw = r#"{
        "openapi": "3.0.0",
        "info": { "title": "Test Pangolin API", "version": "v1" },
        "servers": [{ "url": "/v1" }],
        "paths": {
            "/orgs": {
                "get": {
                    "description": "List all organizations",
                    "tags": ["Organization"],
                    "parameters": [],
                    "responses": {}
                }
            },
            "/org/{orgId}": {
                "delete": {
                    "description": "Delete an organization",
                    "tags": ["Organization"],
                    "parameters": [
                        {
                            "name": "orgId",
                            "in": "path",
                            "required": true,
                            "schema": { "type": "string" }
                        }
                    ],
                    "responses": {}
                }
            }
        }
    }"#;
    SwaggerSpec::from_json(raw).expect("valid test spec")
}

/// Parse an MCP Streamable HTTP response body (supports both JSON and `text/event-stream`).
fn parse_mcp_body(content_type: &str, body: &str) -> Value {
    if content_type.contains("text/event-stream") {
        let mut last_data: Option<String> = None;
        for line in body.lines() {
            if let Some(rest) = line.strip_prefix("data:") {
                let trimmed = rest.trim();
                if !trimmed.is_empty() {
                    last_data = Some(trimmed.to_string());
                }
            }
        }
        let payload = last_data.expect("SSE response must contain a data: event");
        serde_json::from_str(&payload).expect("valid JSON in SSE data")
    } else {
        serde_json::from_str(body).expect("valid JSON response")
    }
}

async fn start_mock_pangolin_api() -> (String, tokio::task::JoinHandle<()>) {
    let app = Router::new().route(
        "/v1/orgs",
        get(|headers: axum::http::HeaderMap| async move {
            let auth = headers
                .get(axum::http::header::AUTHORIZATION)
                .and_then(|v| v.to_str().ok())
                .unwrap_or("");
            if auth != "Bearer test-pangolin-secret" {
                return (
                    axum::http::StatusCode::UNAUTHORIZED,
                    Json(json!({ "error": "unauthorized" })),
                );
            }
            (
                axum::http::StatusCode::OK,
                Json(json!({
                    "orgs": [
                        { "orgId": "nloreee", "name": "nloreee.it" }
                    ]
                })),
            )
        }),
    );

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let handle = tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    (format!("http://{addr}/v1"), handle)
}

async fn start_mcp_http_server(
    base_url: String,
    read_only: bool,
    auth_token: Option<String>,
) -> (String, CancellationToken, tokio::task::JoinHandle<()>) {
    let service = PangolinService::new(
        test_openapi_spec(),
        "test-pangolin-secret".to_string(),
        base_url,
        read_only,
    )
    .expect("service creation");

    let config = HttpServerConfig {
        host: "127.0.0.1".to_string(),
        port: 0,
        endpoint: "/mcp".to_string(),
        auth_token,
        stateful: true,
    };

    let ct = CancellationToken::new();
    let router = build_router(service, &config, ct.clone());
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();

    let shutdown_ct = ct.clone();
    let handle = tokio::spawn(async move {
        let _ = axum::serve(listener, router)
            .with_graceful_shutdown(async move {
                shutdown_ct.cancelled().await;
            })
            .await;
    });

    (format!("http://{addr}"), ct, handle)
}

#[test]
fn test_pangolin_client_debug_redacts_api_key() {
    let client =
        PangolinClient::new("https://api.example.com/v1", "super-secret-api-key".into()).unwrap();
    let debug_str = format!("{client:?}");
    assert!(!debug_str.contains("super-secret-api-key"));
    assert!(debug_str.contains("[REDACTED]"));
}

#[tokio::test]
async fn test_health_endpoint_and_auth_enforcement() {
    let (mock_url, mock_handle) = start_mock_pangolin_api().await;
    let (mcp_base, ct, mcp_handle) = start_mcp_http_server(
        mock_url,
        true,
        Some("internal-hub-bearer-secret".to_string()),
    )
    .await;

    let http = reqwest::Client::new();

    // 1. /health must succeed without auth and not leak secrets
    let health = http.get(format!("{mcp_base}/health")).send().await.unwrap();
    assert_eq!(health.status(), 200);
    let health_text = health.text().await.unwrap();
    assert!(!health_text.contains("test-pangolin-secret"));
    assert!(!health_text.contains("internal-hub-bearer-secret"));
    let health_json: Value = serde_json::from_str(&health_text).unwrap();
    assert_eq!(health_json["status"], "ok");
    assert_eq!(health_json["service"], "mcp-pangolin");

    // 2. /mcp without token -> 401
    let init_payload = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": {
            "protocolVersion": "2025-03-26",
            "capabilities": {},
            "clientInfo": { "name": "test-client", "version": "1.0.0" }
        }
    });

    let unauth = http
        .post(format!("{mcp_base}/mcp"))
        .header("Accept", "application/json, text/event-stream")
        .json(&init_payload)
        .send()
        .await
        .unwrap();
    assert_eq!(unauth.status(), 401);

    // 3. /mcp with wrong token -> 401
    let wrong = http
        .post(format!("{mcp_base}/mcp"))
        .header("Accept", "application/json, text/event-stream")
        .header("Authorization", "Bearer wrong-token")
        .json(&init_payload)
        .send()
        .await
        .unwrap();
    assert_eq!(wrong.status(), 401);

    // 4. /mcp with valid token -> 200 + Mcp-Session-Id + handshake + tools/list + tools/call
    let init_resp = http
        .post(format!("{mcp_base}/mcp"))
        .header("Accept", "application/json, text/event-stream")
        .header("Authorization", "Bearer internal-hub-bearer-secret")
        .json(&init_payload)
        .send()
        .await
        .unwrap();
    assert_eq!(init_resp.status(), 200);

    let session_id = init_resp
        .headers()
        .get("mcp-session-id")
        .expect("Mcp-Session-Id header must be present in stateful mode")
        .to_str()
        .unwrap()
        .to_string();
    let init_ct = init_resp
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();
    let init_body = parse_mcp_body(&init_ct, &init_resp.text().await.unwrap());
    assert_eq!(init_body["result"]["serverInfo"]["name"], "mcp-pangolin");

    // Send notifications/initialized
    let notif = http
        .post(format!("{mcp_base}/mcp"))
        .header("Accept", "application/json, text/event-stream")
        .header("Authorization", "Bearer internal-hub-bearer-secret")
        .header("Mcp-Session-Id", &session_id)
        .json(&json!({
            "jsonrpc": "2.0",
            "method": "notifications/initialized"
        }))
        .send()
        .await
        .unwrap();
    assert!(notif.status().is_success());

    // tools/list in read-only mode -> only GET /orgs tool ("orgs") with readOnlyHint=true
    let list_resp = http
        .post(format!("{mcp_base}/mcp"))
        .header("Accept", "application/json, text/event-stream")
        .header("Authorization", "Bearer internal-hub-bearer-secret")
        .header("Mcp-Session-Id", &session_id)
        .json(&json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/list"
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(list_resp.status(), 200);
    let list_ct = list_resp
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();
    let list_body = parse_mcp_body(&list_ct, &list_resp.text().await.unwrap());
    let tools = list_body["result"]["tools"].as_array().unwrap();
    assert_eq!(tools.len(), 1);
    assert_eq!(tools[0]["name"], "orgs");
    assert_eq!(tools[0]["annotations"]["readOnlyHint"], true);

    // Concurrent tools/call for non-destructive GET tool ("orgs")
    let (res_a, res_b) = tokio::join!(
        http.post(format!("{mcp_base}/mcp"))
            .header("Accept", "application/json, text/event-stream")
            .header("Authorization", "Bearer internal-hub-bearer-secret")
            .header("Mcp-Session-Id", &session_id)
            .json(&json!({
                "jsonrpc": "2.0",
                "id": 3,
                "method": "tools/call",
                "params": { "name": "orgs", "arguments": {} }
            }))
            .send(),
        http.post(format!("{mcp_base}/mcp"))
            .header("Accept", "application/json, text/event-stream")
            .header("Authorization", "Bearer internal-hub-bearer-secret")
            .header("Mcp-Session-Id", &session_id)
            .json(&json!({
                "jsonrpc": "2.0",
                "id": 4,
                "method": "tools/call",
                "params": { "name": "orgs", "arguments": {} }
            }))
            .send()
    );

    for resp in [res_a.unwrap(), res_b.unwrap()] {
        assert_eq!(resp.status(), 200);
        let ct_hdr = resp
            .headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_string();
        let body = parse_mcp_body(&ct_hdr, &resp.text().await.unwrap());
        assert_eq!(body["result"]["isError"], false);
        let text = body["result"]["content"][0]["text"].as_str().unwrap();
        assert!(text.contains("nloreee.it"));
    }

    // Attempting to call a write tool directly in read-only mode must be blocked
    let blocked_resp = http
        .post(format!("{mcp_base}/mcp"))
        .header("Accept", "application/json, text/event-stream")
        .header("Authorization", "Bearer internal-hub-bearer-secret")
        .header("Mcp-Session-Id", &session_id)
        .json(&json!({
            "jsonrpc": "2.0",
            "id": 5,
            "method": "tools/call",
            "params": { "name": "delete_org_by_orgId", "arguments": { "orgId": "nloreee" } }
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(blocked_resp.status(), 200);
    let blocked_ct = blocked_resp
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();
    let blocked_body = parse_mcp_body(&blocked_ct, &blocked_resp.text().await.unwrap());
    assert_eq!(blocked_body["result"]["isError"], true);
    let blocked_text = blocked_body["result"]["content"][0]["text"]
        .as_str()
        .unwrap();
    assert!(blocked_text.contains("read-only mode"));

    ct.cancel();
    mcp_handle.abort();
    mock_handle.abort();
}
