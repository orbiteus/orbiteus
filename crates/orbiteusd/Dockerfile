# Multi-stage kernel image (T24.1). Non-root.
FROM rust:bookworm AS build
WORKDIR /src
COPY . .
RUN --mount=type=cache,id=orbiteus-cargo-git,target=/usr/local/cargo/git \
    --mount=type=cache,id=orbiteus-cargo-registry,target=/usr/local/cargo/registry \
    --mount=type=cache,id=orbiteus-target,target=/src/target \
    cargo build --release -p orbiteusd -j "$(nproc)" \
    && cp /src/target/release/orbiteusd /orbiteusd

FROM gcr.io/distroless/cc-debian12:nonroot
COPY --from=build /etc/ssl/certs/ca-certificates.crt /etc/ssl/certs/ca-certificates.crt
COPY --from=build /orbiteusd /usr/local/bin/orbiteusd
COPY crates/orbiteus-store/migrations /usr/share/orbiteus/migrations
COPY modules /usr/share/orbiteus/modules
COPY app.toml /app/app.toml
WORKDIR /app
ENV ORB_MIGRATIONS_PATH=/usr/share/orbiteus/migrations
ENV ORB_MODULES_PATH=/usr/share/orbiteus/modules
ENV ORB_APP_TOML=/app/app.toml
USER nonroot
ENTRYPOINT ["/usr/local/bin/orbiteusd"]
CMD ["serve"]
