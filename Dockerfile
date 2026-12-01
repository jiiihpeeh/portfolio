# syntax=docker/dockerfile:1

FROM rust:1-slim-bookworm AS web

RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl \
    && rm -rf /var/lib/apt/lists/*

RUN rustup target add wasm32-unknown-unknown

ARG TRUNK_VERSION=0.22.2
RUN curl -fsSL "https://github.com/trunk-rs/trunk/releases/download/v${TRUNK_VERSION}/trunk-x86_64-unknown-linux-gnu.tar.gz" \
    | tar -xz -C /usr/local/bin

WORKDIR /app
COPY . .
RUN cd frontend && trunk build --release

FROM rust:1-slim-bookworm AS server

RUN apt-get update \
    && apt-get install -y --no-install-recommends build-essential cmake pkg-config \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /app
COPY . .
RUN cargo build --release -p portfolio-server

FROM debian:bookworm-slim AS runtime

RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --uid 10001 --user-group app \
    && mkdir -p /data \
    && chown app:app /data \
    && chmod 700 /data

WORKDIR /app
COPY --from=server /app/target/release/portfolio-server /usr/local/bin/portfolio-server
COPY --from=web /app/frontend/dist /app/frontend/dist

ENV PORT=3000 \
    STATIC_DIR=/app/frontend/dist \
    DATABASE_PATH=/data/portfolio.db

EXPOSE 3000
VOLUME ["/data"]

USER app

HEALTHCHECK --interval=30s --timeout=3s --start-period=10s \
    CMD curl -fsS http://127.0.0.1:3000/api/health || exit 1

CMD ["portfolio-server"]
