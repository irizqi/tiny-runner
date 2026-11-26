FROM rust:1-bookworm AS build
WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY src ./src
RUN cargo build --locked --release

FROM debian:bookworm-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates git podman \
    && rm -rf /var/lib/apt/lists/*
COPY --from=build /app/target/release/tiny-runner /usr/local/bin/tiny-runner
RUN mkdir -p /data /var/lib/containers
ENV BIND=0.0.0.0:3000 \
    DATABASE_URL=sqlite:///data/runner.db?mode=rwc \
    DATA_DIR=/data \
    CONCURRENCY=1 \
    RETENTION_SECS=604800 \
    MAX_LOG_BYTES=10485760 \
    RUST_LOG=tiny_runner=info,tower_http=info
EXPOSE 3000
VOLUME ["/data"]
ENTRYPOINT ["tiny-runner"]
