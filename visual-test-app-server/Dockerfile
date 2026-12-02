FROM rust:1-bookworm AS builder

WORKDIR /app

COPY Cargo.toml Cargo.lock ./
COPY api ./api
COPY engine ./engine
COPY server ./server

RUN cargo build --release --locked --package visual-test-app-server --bin visual-test-app-server

FROM debian:bookworm-slim

RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --create-home --uid 10001 appuser

COPY --from=builder /app/target/release/visual-test-app-server /usr/local/bin/visual-test-app-server

USER appuser

ENV VISUAL_TEST_APP_SERVER_ADDR=0.0.0.0:8787
EXPOSE 8787

CMD ["visual-test-app-server"]
