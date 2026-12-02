use anyhow::{Context, Result};
use clap::{Parser, ValueEnum};
use mcp_pangolin::http::{self, HttpServerConfig};
use mcp_pangolin::service::PangolinService;
use mcp_pangolin::swagger::SwaggerSpec;
use rmcp::{transport::stdio, ServiceExt};
use std::path::PathBuf;
use tracing::info;
use tracing_subscriber::EnvFilter;

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
enum TransportMode {
    /// Standard input/output transport (local CLI / debugging)
    Stdio,
    /// Streamable HTTP MCP transport (Docker / remote MCP hub backend)
    Http,
}

#[derive(Parser)]
#[command(
    name = "mcp-pangolin",
    about = "MCP server for Pangolin Integration API",
    long_about = "MCP server that exposes all Pangolin API endpoints as tools.\n\n\
                  The server loads an OpenAPI/Swagger specification and exposes all endpoints as MCP tools.\n\
                  Supports both STDIO (local/debugging) and Streamable HTTP (Docker/backend) transports.\n\n\
                  Environment variables:\n\
                  - PANGOLIN_API_KEY: API key for authentication (required)\n\
                  - PANGOLIN_BASE_URL: Base URL for the Pangolin API (required)\n\
                  - PANGOLIN_READ_ONLY: Set to 'true' to enable read-only mode (optional)\n\
                  - PANGOLIN_OPENAPI_FILE: Path to OpenAPI JSON file\n\
                  - MCP_TRANSPORT: Transport mode: 'stdio' (default) or 'http'\n\
                  - MCP_HOST: HTTP listen address (default: 127.0.0.1)\n\
                  - MCP_PORT: HTTP listen port (default: 8080)\n\
                  - MCP_ENDPOINT: HTTP MCP endpoint path (default: /mcp)\n\
                  - MCP_AUTH_TOKEN: Optional Bearer token for protecting the HTTP MCP endpoint",
    version
)]
struct Args {
    /// Path to the OpenAPI/Swagger JSON specification file
    #[arg(short, long, env = "PANGOLIN_OPENAPI_FILE")]
    openapi: Option<PathBuf>,

    /// Inline OpenAPI/Swagger JSON specification (alternative to --openapi file)
    #[arg(long, env = "PANGOLIN_OPENAPI_JSON")]
    openapi_json: Option<String>,

    /// Pangolin API key for authentication
    #[arg(short = 'k', long, env = "PANGOLIN_API_KEY")]
    api_key: Option<String>,

    /// Base URL for the Pangolin API (e.g., https://pangolin.example.com/v1)
    #[arg(short, long, env = "PANGOLIN_BASE_URL")]
    base_url: Option<String>,

    /// Enable read-only mode (only GET operations are allowed)
    #[arg(short, long, env = "PANGOLIN_READ_ONLY", default_value = "false")]
    read_only: bool,

    /// MCP transport mode ('stdio' or 'http')
    #[arg(long, env = "MCP_TRANSPORT", value_enum, default_value_t = TransportMode::Stdio)]
    transport: TransportMode,

    /// Listen host for Streamable HTTP transport
    #[arg(long, env = "MCP_HOST", default_value = "127.0.0.1")]
    host: String,

    /// Listen port for Streamable HTTP transport
    #[arg(long, env = "MCP_PORT", default_value_t = 8080)]
    port: u16,

    /// HTTP endpoint path for Streamable HTTP transport
    #[arg(long, env = "MCP_ENDPOINT", default_value = "/mcp")]
    endpoint: String,

    /// Optional Bearer token required on HTTP MCP requests (internal auth, separate from Pangolin API key)
    #[arg(long, env = "MCP_AUTH_TOKEN")]
    auth_token: Option<String>,

    /// Disable stateful MCP sessions in HTTP mode (default: stateful sessions enabled)
    #[arg(long, env = "MCP_STATELESS", default_value = "false")]
    stateless: bool,

    /// Run a local HTTP healthcheck against http://127.0.0.1:<port>/health and exit
    #[arg(long, default_value = "false")]
    healthcheck: bool,
}

impl std::fmt::Debug for Args {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Args")
            .field("openapi", &self.openapi)
            .field(
                "openapi_json",
                &self.openapi_json.as_ref().map(|_| "<inline>"),
            )
            .field("api_key", &self.api_key.as_ref().map(|_| "[REDACTED]"))
            .field("base_url", &self.base_url)
            .field("read_only", &self.read_only)
            .field("transport", &self.transport)
            .field("host", &self.host)
            .field("port", &self.port)
            .field("endpoint", &self.endpoint)
            .field(
                "auth_token",
                &self.auth_token.as_ref().map(|_| "[REDACTED]"),
            )
            .field("stateless", &self.stateless)
            .field("healthcheck", &self.healthcheck)
            .finish()
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    let args = Args::parse();

    // Fast-path Docker healthcheck mode (does not require Pangolin credentials)
    if args.healthcheck {
        return http::run_healthcheck(args.port).await;
    }

    // Initialize logging to stderr (NEVER stdout for stdio transport!)
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .with_writer(std::io::stderr)
        .init();

    info!(
        transport = ?args.transport,
        read_only = args.read_only,
        "Starting MCP Pangolin server"
    );

    let api_key = args
        .api_key
        .filter(|k| !k.trim().is_empty())
        .context("PANGOLIN_API_KEY (or --api-key) is required")?;

    let base_url = args
        .base_url
        .filter(|u| !u.trim().is_empty())
        .context("PANGOLIN_BASE_URL (or --base-url) is required")?;

    // Load the OpenAPI spec
    let spec = if let Some(openapi_path) = &args.openapi {
        info!("Loading OpenAPI spec from file: {:?}", openapi_path);
        SwaggerSpec::from_file(openapi_path.to_str().context("Invalid path")?)
            .context("Failed to load OpenAPI specification from file")?
    } else if let Some(openapi_json) = &args.openapi_json {
        info!("Loading OpenAPI spec from inline JSON");
        SwaggerSpec::from_json(openapi_json)
            .context("Failed to parse inline OpenAPI specification")?
    } else {
        anyhow::bail!(
            "Either --openapi (file path) or --openapi-json (inline JSON) must be provided.\n\n\
             Examples:\n\
             \n\
             1. Load from file:\n\
                mcp-pangolin --openapi pangolin-api.json --api-key YOUR_KEY --base-url https://api.example.com/v1\n\
             \n\
             2. Load from inline JSON:\n\
                mcp-pangolin --openapi-json '{{...}}' --api-key YOUR_KEY --base-url https://api.example.com/v1"
        );
    };

    info!(
        "Loaded OpenAPI spec: {} v{}",
        spec.info.title, spec.info.version
    );

    // Create the MCP service
    let service = PangolinService::new(spec, api_key, base_url, args.read_only)
        .context("Failed to create Pangolin service")?;

    match args.transport {
        TransportMode::Stdio => {
            info!("Starting stdio transport...");
            let server = service
                .serve(stdio())
                .await
                .context("Failed to start MCP server")?;

            tokio::select! {
                res = server.waiting() => {
                    res?;
                }
                _ = http::wait_for_shutdown_signal() => {
                    info!("Shutdown signal received, stopping stdio MCP server");
                }
            }
            info!("MCP server stopped");
        }
        TransportMode::Http => {
            let http_config = HttpServerConfig {
                host: args.host,
                port: args.port,
                endpoint: args.endpoint,
                auth_token: args.auth_token.filter(|t| !t.trim().is_empty()),
                stateful: !args.stateless,
            };
            http::serve_http(service, http_config).await?;
        }
    }

    Ok(())
}
