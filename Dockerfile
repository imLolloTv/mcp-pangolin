# syntax=docker/dockerfile:1

FROM rust:1-bookworm AS builder

WORKDIR /app

# reqwest's default TLS backend uses OpenSSL.
RUN apt-get update \
    && apt-get install -y --no-install-recommends pkg-config libssl-dev \
    && rm -rf /var/lib/apt/lists/*

COPY Cargo.toml Cargo.lock ./
COPY server/Cargo.toml server/Cargo.toml
COPY server/src server/src

RUN cargo build --release --locked --package mcp-pangolin

FROM debian:bookworm-slim AS runtime

RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates libssl3 \
    && rm -rf /var/lib/apt/lists/* \
    && groupadd --system --gid 10001 mcp \
    && useradd --system --uid 10001 --gid mcp --home-dir /nonexistent --shell /usr/sbin/nologin mcp

COPY --from=builder /app/target/release/mcp-pangolin /usr/local/bin/mcp-pangolin

# Safe defaults for containerized backend deployment (override via env vars as needed)
ENV MCP_TRANSPORT=http \
    MCP_HOST=0.0.0.0 \
    MCP_PORT=8080 \
    MCP_ENDPOINT=/mcp \
    PANGOLIN_READ_ONLY=true \
    RUST_LOG=info

EXPOSE 8080

USER 10001:10001

HEALTHCHECK --interval=30s --timeout=5s --start-period=10s --retries=3 \
    CMD ["/usr/local/bin/mcp-pangolin", "--healthcheck"]

ENTRYPOINT ["/usr/local/bin/mcp-pangolin"]
