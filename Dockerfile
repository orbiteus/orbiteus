# Kernel binary + kernel SQL. SPA image is separate.
FROM rust:bookworm AS build
WORKDIR /src
COPY . .
RUN --mount=type=cache,id=orbiteus-cargo-git,target=/usr/local/cargo/git \
    --mount=type=cache,id=orbiteus-cargo-registry,target=/usr/local/cargo/registry \
    --mount=type=cache,id=orbiteus-target,target=/src/target \
    cargo build --release -p orbiteusd \
    && cp /src/target/release/orbiteusd /orbiteusd

FROM debian:bookworm-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/*
COPY --from=build /orbiteusd /usr/local/bin/orbiteusd
COPY crates/orbiteus-store/migrations /usr/share/orbiteus/migrations
COPY app.toml /app/app.toml
WORKDIR /app
ENV ORB_MIGRATIONS_PATH=/usr/share/orbiteus/migrations
ENV ORB_APP_TOML=/app/app.toml
ENTRYPOINT ["orbiteusd"]
CMD ["migrate"]
