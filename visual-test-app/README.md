# Visual Test App

Desktop client for the visual regression review workflow. It connects to the
visual-test-app server over HTTP: browsing the catalog of screenshot sets,
creating comparisons, displaying classification results and diff images, and
saving review decisions.

## Tech stack

- **Rust** — gpui-kit (GPU-rendered desktop UI framework)
- **reqwest** — HTTP client for the server API

## Getting started

Prerequisites: a recent stable Rust toolchain, and the visual-test-app server
running (see the server repository's README).

### Run

```bash
cargo run
```

The server URL is compiled into the binary. It uses `http://127.0.0.1:8787`
when `VISUAL_TEST_APP_SERVER_URL` is unset. To point a build at another server:

```bash
VISUAL_TEST_APP_SERVER_URL=https://example.com cargo run
```

The same prefix works for `cargo build --release`. Launching the finished
binary does not require the variable.

## Development checks

```bash
cargo fmt
cargo clippy --all-targets -- -D warnings
```

## Documentation

- [System overview](docs/system-overview.md) — application structure, module
  organization, runtime flow
- [Behavior](docs/behavior.md) — what the app must do from the user's point
  of view
- [Constraints](docs/constraints.md) — non-obvious constraints that are easy
  to violate accidentally

For AI agents working in this repository:

- [AGENTS.md](AGENTS.md) — rules for changing this repository
- [Writing style](docs/writing-style.md) — how code is written
