TRUNK ?= trunk
PORT ?= 3000

.PHONY: help install dev-web dev-server build build-web build-server run test fmt clippy clean

help:
	@printf '%s\n' \
	  'make build        Build the frontend (release) and the server' \
	  'make run          Build, then run the server' \
	  'make dev-web      Watch and rebuild the WASM/CSS bundle' \
	  'make dev-server   Run the Axum server (set ADMIN_PASSWORD)' \
	  'make test         Run all Rust tests' \
	  'make fmt          Format the workspace' \
	  'make clippy       Lint the workspace' \
	  'make clean        Remove build artefacts'

install:
	cargo install trunk --locked

dev-web:
	cd frontend && $(TRUNK) watch

dev-server:
	PORT=$(PORT) cargo run -p portfolio-server

build-web:
	cd frontend && $(TRUNK) build --release

build-server:
	cargo build --release -p portfolio-server

build: build-web build-server

run: build
	STATIC_DIR=frontend/dist ./target/release/portfolio-server

test:
	cargo test --workspace

fmt:
	cargo fmt --all

clippy:
	cargo clippy --workspace --all-targets -- -D warnings

clean:
	cargo clean
	rm -rf frontend/dist
