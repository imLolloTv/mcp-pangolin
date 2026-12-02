<h1 align="center">MCP Pangolin</h1>

<p align="center">
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-blue.svg" alt="License: MIT"/></a>
  <a href="https://www.rust-lang.org/"><img src="https://img.shields.io/badge/rust-stable-orange.svg" alt="Rust"/></a>
</p>

<p align="center">
  <strong>A Model Context Protocol (MCP) server that exposes your Pangolin Integration API to Claude and other MCP-compatible AI assistants.</strong>
</p>

<p align="center">
  <img src="assets/architecture.svg" alt="MCP Pangolin Architecture" width="100%"/>
</p>

---

## Sponsors

<table>
  <tr>
    <td align="center" width="175">
      <a href="https://france-nuage.fr/?mtm_source=github&mtm_medium=sponsor&mtm_campaign=france-nuage&mtm_content=mcp-pangolin">
        <img src="assets/sponsors/france-nuage.svg" height="60" alt="France-Nuage"/><br/>
        <b>France-Nuage</b>
      </a><br/>
      <sub>Sovereign French cloud paired with self-hosted tunnels. EU end-to-end.</sub>
    </td>
    <td align="center" width="175">
      <a href="https://www.hook0.com/?mtm_source=github&mtm_medium=sponsor&mtm_campaign=hook0&mtm_content=mcp-pangolin">
        <img src="assets/sponsors/hook0.png" height="60" alt="Hook0"/><br/>
        <b>Hook0</b>
      </a><br/>
      <sub>Self-hosted Webhooks-as-a-Service behind your Pangolin tunnels.</sub>
    </td>
    <td align="center" width="175">
      <a href="https://getnatalia.com/?mtm_source=github&mtm_medium=sponsor&mtm_campaign=natalia&mtm_content=mcp-pangolin">
        <img src="assets/sponsors/natalia.svg" height="60" alt="Natalia"/><br/>
        <b>Natalia</b>
      </a><br/>
      <sub>Self-host your stack, let Natalia answer customer calls 24/7.</sub>
    </td>
    <td align="center" width="175">
      <a href="https://netir.fr/?mtm_source=github&mtm_medium=sponsor&mtm_campaign=netir&mtm_content=mcp-pangolin">
        <img src="assets/sponsors/netir.svg" height="60" alt="Netir"/><br/>
        <b>Netir</b>
      </a><br/>
      <sub>Hire vetted French freelance self-hosting infra experts.</sub>
    </td>
  </tr>
  <tr>
    <td align="center" width="233">
      <a href="https://nobullshitconseil.com/?mtm_source=github&mtm_medium=sponsor&mtm_campaign=nbc&mtm_content=mcp-pangolin">
        <img src="assets/sponsors/nobullshitconseil.svg" height="60" alt="NoBullshitConseil"/><br/>
        <b>NoBullshitConseil</b>
      </a><br/>
      <sub>Tech advisory without the bullshit. Infra &amp; sovereignty strategy.</sub>
    </td>
    <td align="center" width="233">
      <a href="https://qualneo.fr/?mtm_source=github&mtm_medium=sponsor&mtm_campaign=qualneo&mtm_content=mcp-pangolin">
        <img src="assets/sponsors/qualneo.svg" height="60" alt="Qualneo"/><br/>
        <b>Qualneo</b>
      </a><br/>
      <sub>Qualiopi LMS you can self-host. 32 indicators wired in.</sub>
    </td>
    <td align="center" width="233">
      <a href="https://recapro.ai/?mtm_source=github&mtm_medium=sponsor&mtm_campaign=recapro&mtm_content=mcp-pangolin">
        <img src="assets/sponsors/recapro.png" height="60" alt="Recapro"/><br/>
        <b>Recapro</b>
      </a><br/>
      <sub>Sovereign AI meeting notes hosted behind your own tunnels.</sub>
    </td>
  </tr>
</table>

> **Interested in sponsoring?** [Get in touch](mailto:rust@fgribreau.com)

## Overview

This project provides an MCP server that exposes all Pangolin API endpoints as tools, enabling AI assistants to manage your Pangolin infrastructure including organizations, sites, resources, roles, users, and more.

## Features

- Full coverage of Pangolin Integration API endpoints
- **Read-only mode** via `PANGOLIN_READ_ONLY` environment variable
- Bearer token authentication via `PANGOLIN_API_KEY`
- Automatic tool generation from OpenAPI/Swagger specification
- Support for path parameters, query parameters, and request bodies

---

## Quick Start

### Prerequisites

- Rust stable ([install](https://rustup.rs/))
- A Pangolin instance with API access
- A Pangolin API key

### 1. Build the project

```bash
git clone https://github.com/FGRibreau/mcp-pangolin.git
cd mcp-pangolin
cargo build --release
```

### 2. Run the MCP server

```bash
./target/release/mcp-pangolin \
  --openapi pangolin-api.json \
  --api-key YOUR_API_KEY \
  --base-url https://your-pangolin-instance.com/v1
```

The server will:
1. Load the OpenAPI specification
2. Generate tool definitions for all endpoints
3. Start listening on stdin/stdout for MCP messages

### Read-Only Mode

To run the server in read-only mode (only GET operations are allowed):

```bash
./target/release/mcp-pangolin \
  --openapi pangolin-api.json \
  --api-key YOUR_API_KEY \
  --base-url https://your-pangolin-instance.com/v1 \
  --read-only
```

Or via environment variable:

```bash
export PANGOLIN_READ_ONLY=true
./target/release/mcp-pangolin \
  --openapi pangolin-api.json \
  --api-key YOUR_API_KEY \
  --base-url https://your-pangolin-instance.com/v1
```

## Configuration

### Environment Variables

| Variable | Description | Required |
|----------|-------------|----------|
| `PANGOLIN_API_KEY` | API key for Bearer token authentication | Yes |
| `PANGOLIN_BASE_URL` | Base URL for the Pangolin API | Yes |
| `PANGOLIN_OPENAPI_FILE` | Path to OpenAPI specification file | Yes* |
| `PANGOLIN_OPENAPI_JSON` | Inline OpenAPI specification JSON | Yes* |
| `PANGOLIN_READ_ONLY` | Set to `true` to enable read-only mode | No |

*Either `PANGOLIN_OPENAPI_FILE` or `PANGOLIN_OPENAPI_JSON` must be provided.

### Claude Code

Add the following to your Claude Code MCP settings:

```bash
claude mcp add pangolin \
  --command /path/to/mcp-pangolin \
  --args "--openapi" "/path/to/pangolin-api.json" "--base-url" "https://your-pangolin-instance.com/v1" \
  --env "PANGOLIN_API_KEY=YOUR_API_KEY"
```

For read-only mode:

```bash
claude mcp add pangolin \
  --command /path/to/mcp-pangolin \
  --args "--openapi" "/path/to/pangolin-api.json" "--base-url" "https://your-pangolin-instance.com/v1" "--read-only" \
  --env "PANGOLIN_API_KEY=YOUR_API_KEY"
```

Or manually add it to your MCP settings file:

```json
{
  "mcpServers": {
    "pangolin": {
      "command": "/path/to/mcp-pangolin",
      "args": [
        "--openapi", "/path/to/pangolin-api.json",
        "--base-url", "https://your-pangolin-instance.com/v1"
      ],
      "env": {
        "PANGOLIN_API_KEY": "YOUR_API_KEY",
        "PANGOLIN_READ_ONLY": "true"
      }
    }
  }
}
```

### Claude Desktop

Add to `~/Library/Application Support/Claude/claude_desktop_config.json` (macOS) or `%APPDATA%\Claude\claude_desktop_config.json` (Windows):

```json
{
  "mcpServers": {
    "pangolin": {
      "command": "/absolute/path/to/mcp-pangolin",
      "args": [
        "--openapi", "/absolute/path/to/pangolin-api.json",
        "--base-url", "https://your-pangolin-instance.com/v1"
      ],
      "env": {
        "PANGOLIN_API_KEY": "YOUR_API_KEY"
      }
    }
  }
}
```

## Usage Examples

Once configured, you can ask Claude questions like:

- *"List all organizations in Pangolin"*
- *"Show me the sites for organization 'my-org'"*
- *"What resources are available in site 123?"*
- *"List all users in the organization"*
- *"Show me the roles configured for this resource"*

And with write access (when not in read-only mode):

- *"Create a new site called 'production-us'"*
- *"Add user john@example.com to the admin role"*
- *"Update the resource configuration for the API gateway"*

## Available Tools

The MCP server generates tools based on the Pangolin OpenAPI specification. Below are the main categories:

### Organizations

| Tool | Description |
|------|-------------|
| `orgs` | List all organizations |
| `org_by_orgId` | Get an organization by ID |
| `create_org` | Create a new organization |
| `update_org_by_orgId` | Update an organization |
| `delete_org_by_orgId` | Delete an organization |

### Sites

| Tool | Description |
|------|-------------|
| `org_by_orgId_sites` | List all sites in an organization |
| `site_by_siteId` | Get a site by ID |
| `create_org_by_orgId_site` | Create a new site |
| `update_site_by_siteId` | Update a site |
| `delete_site_by_siteId` | Delete a site |

### Resources

| Tool | Description |
|------|-------------|
| `org_by_orgId_resources` | List resources for an organization |
| `resource_by_resourceId` | Get a resource by ID |
| `create_org_by_orgId_resource` | Create a resource |
| `update_resource_by_resourceId` | Update a resource |
| `delete_resource_by_resourceId` | Delete a resource |

### Site Resources

| Tool | Description |
|------|-------------|
| `org_by_orgId_site_resources` | List all site resources for an organization |
| `site_resource_by_siteResourceId` | Get a specific site resource |
| `create_org_by_orgId_site_resource` | Create a new site resource |
| `update_site_resource_by_siteResourceId` | Update a site resource |
| `delete_site_resource_by_siteResourceId` | Delete a site resource |

### Targets

| Tool | Description |
|------|-------------|
| `resource_by_resourceId_targets` | List targets for a resource |
| `target_by_targetId` | Get a target |
| `create_resource_by_resourceId_target` | Create a target |
| `update_target_by_targetId` | Update a target |
| `delete_target_by_targetId` | Delete a target |

### Users

| Tool | Description |
|------|-------------|
| `org_by_orgId_users` | List users in an organization |
| `org_by_orgId_user_by_userId` | Get a user in an organization |
| `create_org_by_orgId_user` | Create an organization user |
| `update_org_by_orgId_user_by_userId` | Update a user |
| `delete_org_by_orgId_user_by_userId` | Remove a user from an organization |

### Roles

| Tool | Description |
|------|-------------|
| `org_by_orgId_roles` | List roles in an organization |
| `role_by_roleId` | Get a role |
| `create_org_by_orgId_role` | Create a role |
| `delete_role_by_roleId` | Delete a role |

### Clients

| Tool | Description |
|------|-------------|
| `org_by_orgId_clients` | List all clients for an organization |
| `client_by_clientId` | Get a client by ID |
| `create_org_by_orgId_client` | Create a new client |
| `update_client_by_clientId` | Update a client |
| `delete_client_by_clientId` | Delete a client |

### Identity Providers

| Tool | Description |
|------|-------------|
| `idp` | List all identity providers |
| `idp_by_idpId` | Get an IDP by ID |
| `create_idp_oidc` | Create an OIDC IdP |
| `update_idp_by_idpId_oidc` | Update an OIDC IdP |
| `delete_idp_by_idpId` | Delete an IDP |

### API Keys

| Tool | Description |
|------|-------------|
| `org_by_orgId_api_keys` | List all API keys for an organization |
| `create_org_by_orgId_api_key` | Create a new API key |
| `delete_org_by_orgId_api_key_by_apiKeyId` | Delete an API key |

### Access Tokens

| Tool | Description |
|------|-------------|
| `org_by_orgId_access_tokens` | List all access tokens in an organization |
| `resource_by_resourceId_access_tokens` | List access tokens for a resource |
| `update_resource_by_resourceId_access_token` | Generate a new access token |
| `delete_access_token_by_accessTokenId` | Delete an access token |

### Domains

| Tool | Description |
|------|-------------|
| `org_by_orgId_domains` | List all domains for an organization |
| `org_by_orgId_domain_by_domainId` | Get a domain by ID |
| `org_by_orgId_domain_by_domainId_dns_records` | Get DNS records for a domain |

### Blueprints

| Tool | Description |
|------|-------------|
| `org_by_orgId_blueprints` | List all blueprints for an organization |
| `org_by_orgId_blueprint_by_blueprintId` | Get a blueprint by ID |
| `create_org_by_orgId_blueprint` | Apply a blueprint |

### Logs

| Tool | Description |
|------|-------------|
| `org_by_orgId_logs_request` | Query the request audit log |
| `org_by_orgId_logs_analytics` | Query request audit analytics |

## CLI Reference

```
mcp-pangolin [OPTIONS]

Options:
  -o, --openapi <OPENAPI>        Path to OpenAPI/Swagger JSON specification file
                                 [env: PANGOLIN_OPENAPI_FILE]

      --openapi-json <JSON>      Inline OpenAPI/Swagger JSON specification
                                 [env: PANGOLIN_OPENAPI_JSON]

  -k, --api-key <API_KEY>        Pangolin API key for authentication
                                 [env: PANGOLIN_API_KEY]

  -b, --base-url <BASE_URL>      Base URL for the Pangolin API
                                 [env: PANGOLIN_BASE_URL]

  -r, --read-only                Enable read-only mode (only GET operations)
                                 [env: PANGOLIN_READ_ONLY]

      --transport <TRANSPORT>    MCP transport: 'stdio' (default) or 'http'
                                 [env: MCP_TRANSPORT]

      --host <HOST>              HTTP listen address (default: 127.0.0.1)
                                 [env: MCP_HOST]

      --port <PORT>              HTTP listen port (default: 8080)
                                 [env: MCP_PORT]

      --endpoint <ENDPOINT>      HTTP MCP endpoint path (default: /mcp)
                                 [env: MCP_ENDPOINT]

      --auth-token <TOKEN>       Optional Bearer token protecting the HTTP MCP endpoint
                                 [env: MCP_AUTH_TOKEN]

      --stateless                Disable stateful MCP sessions in HTTP mode
                                 [env: MCP_STATELESS]

      --healthcheck              Probe http://127.0.0.1:<port>/health and exit
  -h, --help                     Print help
  -V, --version                  Print version
```

---

## Transports: STDIO & Streamable HTTP

> **Architecture Note:** `mcp-pangolin` is a **specialized internal MCP backend**, **not** a public MCP server. In production, [`nloreee-mcp`](https://github.com/imLolloTv/nloreee-mcp) is the single public MCP entry point (`https://mcp.nloreee.it/mcp`) and connects to `mcp-pangolin` over a private Docker network:
>
> ```
> MCP Client -> https://mcp.nloreee.it/mcp -> nloreee-mcp -> http://mcp-pangolin:8080/mcp -> Pangolin API
> ```

### Local STDIO Mode (CLI / Debugging)

STDIO remains the default transport when running locally:

```bash
PANGOLIN_OPENAPI_FILE=./pangolin-openapi.json \
PANGOLIN_BASE_URL=https://api.example.com/v1 \
PANGOLIN_API_KEY=your-pangolin-api-key \
PANGOLIN_READ_ONLY=true \
./target/release/mcp-pangolin --transport stdio
```

### Streamable HTTP Mode (Docker / Backend Integration)

```bash
MCP_TRANSPORT=http \
MCP_HOST=127.0.0.1 \
MCP_PORT=8080 \
MCP_ENDPOINT=/mcp \
MCP_AUTH_TOKEN=your-internal-bearer-token \
RUST_LOG=info \
PANGOLIN_OPENAPI_FILE=./pangolin-openapi.json \
PANGOLIN_BASE_URL=https://api.example.com/v1 \
PANGOLIN_API_KEY=your-pangolin-api-key \
PANGOLIN_READ_ONLY=true \
./target/release/mcp-pangolin
```

Endpoints exposed in HTTP mode:
- `POST/GET/DELETE <MCP_ENDPOINT>` (default `/mcp`): MCP Streamable HTTP endpoint (stateful sessions via `Mcp-Session-Id`, protected by `Authorization: Bearer <MCP_AUTH_TOKEN>` when configured).
- `GET /health`: Minimal unauthenticated healthcheck (`{"status":"ok","service":"mcp-pangolin","version":"..."}`), exposing no secrets or backend URLs.

---

## Docker & GHCR Deployment

### Pull Pre-Built Multi-Arch Image (`linux/amd64`, `linux/arm64`)

Images are built and published automatically to GitHub Container Registry via `.github/workflows/docker-publish.yml`:

```bash
docker pull ghcr.io/imlollotv/mcp-pangolin:latest
```

Available tags:
- `latest` (on `main`)
- `main` / branch name
- Git version tags (`v*`, semver `X.Y.Z` and `X.Y`)
- Immutable commit SHA (`sha-<7chars>`)

### Build Locally

```bash
docker build -t mcp-pangolin:local .
```

The multi-stage [Dockerfile](Dockerfile) compiles with `rust:1-bookworm` and produces a minimal `debian:bookworm-slim` runtime image running as non-root user `10001:10001`, with `ca-certificates`, `libssl3`, `PANGOLIN_READ_ONLY=true` by default, and a built-in `HEALTHCHECK` (`mcp-pangolin --healthcheck`).

### Environment Variables

Copy `.env.example` to `.env` and fill in your values (never commit `.env`):

| Variable | Default (CLI / Docker) | Description |
|----------|------------------------|-------------|
| `MCP_TRANSPORT` | `stdio` / `http` | Transport mode (`stdio` or `http`) |
| `MCP_HOST` | `127.0.0.1` / `0.0.0.0` | HTTP bind address |
| `MCP_PORT` | `8080` | HTTP listen port |
| `MCP_ENDPOINT` | `/mcp` | Streamable HTTP MCP path |
| `MCP_AUTH_TOKEN` | *(empty)* | Internal Bearer token required on `/mcp` (recommended) |
| `MCP_STATELESS` | `false` | Set `true` to disable stateful `Mcp-Session-Id` sessions |
| `RUST_LOG` | `info` | Tracing log level (always written to `stderr`) |
| `PANGOLIN_BASE_URL` | *(required)* | Pangolin Integration API base URL (e.g. `https://api.example.com/v1`) |
| `PANGOLIN_API_KEY` | *(required)* | Pangolin Integration API key (kept strictly server-side) |
| `PANGOLIN_READ_ONLY` | `false` / `true` | Restrict to `GET` operations only (`true` in Docker by default) |
| `PANGOLIN_OPENAPI_FILE` | *(optional)* | Path to Pangolin OpenAPI JSON file |
| `PANGOLIN_OPENAPI_JSON` | *(optional)* | Inline OpenAPI JSON string (alternative to file) |

### Integration with `nloreee-mcp` (Docker Compose)

See [docker-compose.example.yml](docker-compose.example.yml) for a hardened Compose configuration (`read_only: true`, `cap_drop: [ALL]`, `no-new-privileges:true`, no published host ports, shared external `pangolin` Docker network).

1. Start `mcp-pangolin` attached to the private `pangolin` Docker network (do **not** publish host ports and do **not** create a public Pangolin Resource for it).
2. In `nloreee-mcp`'s `.env`, configure:
   ```env
   PANGOLIN_MCP_URL=http://mcp-pangolin:8080/mcp
   PANGOLIN_MCP_AUTH_TOKEN=<same value as MCP_AUTH_TOKEN in mcp-pangolin>
   ```
3. `nloreee-mcp` will dynamically discover tools from `mcp-pangolin`, expose them under the `pangolin_` prefix (module `pangolin`), enforce per-client RBAC & read/write permissions, and gracefully handle temporary unavailability.

---

## Development

```bash
# Build debug version
cargo build

# Run all tests (unit, read-only mode, Streamable HTTP transport)
cargo test

# Lint and formatting checks
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
```

## Troubleshooting

### "No tools available"

1. Make sure your OpenAPI specification file is valid JSON
2. Check that the file path is correct (in Docker, verify the bind mount `/config/pangolin-openapi.json:ro`)
3. Check container logs (`docker logs mcp-pangolin`)

### "401 Unauthorized" errors

- **Between `nloreee-mcp` and `mcp-pangolin`**: verify `PANGOLIN_MCP_AUTH_TOKEN` in `nloreee-mcp` matches `MCP_AUTH_TOKEN` in `mcp-pangolin`.
- **Between `mcp-pangolin` and Pangolin API**: verify `PANGOLIN_API_KEY` is valid and has the required permissions on your Pangolin instance.

### "Connection refused" or timeouts

1. Verify both `nloreee-mcp` and `mcp-pangolin` are attached to the same Docker network (`pangolin`)
2. Verify `PANGOLIN_MCP_URL=http://mcp-pangolin:8080/mcp` matches the container/service name and `MCP_PORT` / `MCP_ENDPOINT`
3. Verify `PANGOLIN_BASE_URL` includes the correct protocol and API version path (`/v1`)

### Write operations blocked

If you're seeing `"Write operation '...' is not allowed in read-only mode"`:

1. Docker containers default to `PANGOLIN_READ_ONLY=true` for safety
2. Explicitly set `PANGOLIN_READ_ONLY=false` only if you intend to enable write endpoints
3. Remember that `nloreee-mcp` also enforces per-client `canWrite` permissions independently

## Security Considerations

- **Single Public Entry Point**: Never expose `mcp-pangolin` directly to the internet or create a public Pangolin Resource for it. All external MCP traffic must go through `nloreee-mcp` (`https://mcp.nloreee.it/mcp`).
- **Separate Credentials**: `MCP_AUTH_TOKEN` protects the internal `nloreee-mcp -> mcp-pangolin` link; `PANGOLIN_API_KEY` authenticates `mcp-pangolin -> Pangolin API`. Never reuse the same token for both, and `PANGOLIN_API_KEY` is never exposed to MCP clients or logs.
- **Read-Only by Default**: Keep `PANGOLIN_READ_ONLY=true` unless write operations are explicitly required.
- **Container Hardening**: Run as non-root (`10001:10001`), with `read_only: true`, `cap_drop: [ALL]`, and `no-new-privileges:true`.

## Contributing

Contributions are welcome! Please feel free to submit a Pull Request.

## License

MIT License - see [LICENSE](LICENSE) for details.

## Acknowledgments

- Built with [rmcp](https://github.com/anthropics/model-context-protocol) - Rust MCP SDK
- Inspired by the [Model Context Protocol](https://modelcontextprotocol.io/) specification
- Designed for [Pangolin](https://github.com/fosrl/pangolin) - Tunneled Reverse Proxy with Identity and Access Management
