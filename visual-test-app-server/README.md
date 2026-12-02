# Visual Test App Server

Backend for a visual regression review workflow. It stores screenshot-set
metadata in PostgreSQL, screenshot and diff images in S3-compatible object
storage, runs image comparisons asynchronously, and serves the frontend
client over HTTP.

## Tech stack

- **Rust** — Axum (HTTP), SQLx (PostgreSQL), Tokio (async runtime), aws-sdk-s3
- **PostgreSQL + S3-compatible storage** — currently Supabase managed services

## Getting started

Prerequisites: a recent stable Rust toolchain, and a Supabase project (or
compatible PostgreSQL + S3). Copy `.env.example` to `.env` and fill in the
values.

### Run locally

```bash
cargo run -p visual-test-app-server
```

The server binds to `127.0.0.1:8787` by default.

### Run with Docker

```bash
docker build -t visual-test-app-server:local .
docker run --rm -p 8787:8787 \
  --env-file .env \
  -e VISUAL_TEST_APP_SERVER_ADDR=0.0.0.0:8787 \
  visual-test-app-server:local
```

## Development checks

```bash
cargo fmt
cargo clippy --all-targets -- -D warnings
cargo test
```

## Documentation

- [System overview](docs/system-overview.md) — components, data ownership,
  runtime flow
- [Behavior](docs/behavior.md) — comparison lifecycle, classification rules,
  reviews, deletion semantics
- [Constraints](docs/constraints.md) — non-obvious technical decisions that
  must not be removed accidentally

For AI agents working in this repository:

- [AGENTS.md](AGENTS.md) — rules for changing this repository
- [Writing style](docs/writing-style.md) — how code is written
