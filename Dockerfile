# Kernel binary + kernel SQL. T24 adds the SPA image.
FROM rust:bookworm AS build
WORKDIR /src
COPY . .
RUN cargo build --release -p orbiteusd

FROM debian:bookworm-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/*
COPY --from=build /src/target/release/orbiteusd /usr/local/bin/orbiteusd
COPY crates/orbiteus-store/migrations /usr/share/orbiteus/migrations
COPY app.toml /app/app.toml
WORKDIR /app
ENV ORB_MIGRATIONS_PATH=/usr/share/orbiteus/migrations
ENV ORB_APP_TOML=/app/app.toml
ENTRYPOINT ["orbiteusd"]
CMD ["migrate"]
