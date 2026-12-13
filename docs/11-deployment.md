# 11 — Deployment

**Docker Compose is how Orbiteus runs** — laptop, CI, and server. Copy the
repo, copy `.env.example` → `.env`, `docker compose up`. Do not document
“install Postgres/Redis/Node on the host” as the default.

Day 0: compose **db + redis** (tracker **D0**). Host ports **55432**
(Postgres) and **56379** (Redis) bind **127.0.0.1** only; inside the network `db:5432` /
`redis:6379`. Full stack: `nginx`, `orbiteusd`, web, db, redis. Nginx is published on **127.0.0.1:18080** (HTTP) and **18443** (HTTPS) —
not **8080**, which collides with too many local tools. Set `ORB_HTTP_BIND=0.0.0.0`
to listen on the LAN. The kernel still
binds **8080 only inside the compose network**. Redis image **7.2-alpine**
([42](./42-licenses.md)). Redis `requirepass` via `REDIS_PASSWORD`.

Size the stack with `./scripts/compose-host-env.sh`. The script asks **Docker
Engine** for CPU and memory (`docker info`) so Docker Desktop’s VM budget is
used, not the laptop’s raw RAM; if Docker is down it falls back to
`sysctl`/`nproc`. It then takes **80%** of that **memory** budget and splits `mem_limit`,
Postgres `shared_buffers`, Redis `maxmemory`, sqlx/SeaORM pools, and Tokio
workers. It does **not** set per-service CFS `cpus` quotas — those throttle
the request path (nginx / kernel) under concurrent load.

## Default (Rust-native story)

```mermaid
flowchart TB
  subgraph host["Docker host"]
    NGX["nginx :18080/:18443\nTLS 1.3 hybrid ML-KEM, SPA / proxy"]
    KD["orbiteusd :8080 in-network\nRust · Axum · SeaORM"]
    PG[("PostgreSQL 16\n+ pgvector")]
    RD[("Redis 7")]
  end
  Client --> NGX
  NGX -->|"/ (SPA files)"| NGX
  NGX -->|"/api /mcp /health"| KD
  KD --> PG
  KD --> RD
```

File: `docker-compose.yml`. Services: `nginx` (serves `orbiteus-web`
Vite `dist/` + reverse proxy), `orbiteusd`, `orbiteusd worker`,
`db`, `redis`. **No Python.**

Start order: `db`, `redis` healthy ⇒ `orbiteusd migrate` (one-shot service
`migrate` using the same image) ⇒ `orbiteusd serve` ⇒ `nginx`.

Kernel image builds keep Cargo `registry` + `target/` in BuildKit cache
mounts (not copied into the final distroless/slim image). On a laptop,
`target/` is capped at `ORB_BUILD_CACHE_MAX_GB` (default **3**, compose /
`.env`; `0` disables). `orbiteusd check`/`serve`/`migrate`/`worker` prune
when over the cap. This is compiler cache only — not `pgdata` or `files`.

Volumes: `pgdata` (Postgres), `files` mounted at `ORB_FILES_PATH` in
`orbiteusd` (knowledge uploads). Both are in the backup scope
([36-operations-runbook.md](./36-operations-runbook.md)).
Mount `app.toml` read-only into `orbiteusd` (`ORB_APP_TOML`) so white-label
identity survives the image ([40](./40-white-label.md)).

Production `listen 443 ssl` **must** prefer hybrid post-quantum key
exchange ([45](./45-pqc.md), ADR-0040):

```nginx
ssl_protocols TLSv1.3;
ssl_conf_command Groups X25519MLKEM768:X25519:P-256;
```

OpenSSL in the nginx image must be **≥ 3.5**. HTTP to `orbiteusd:8080`
on the compose network stays cleartext.

## nginx essentials (`deploy/v2/nginx.conf`)

```nginx
client_max_body_size 26m;                  # ORB_FILES_MAX_BYTES + multipart overhead

location / {
  root /usr/share/nginx/html;
  try_files $uri /index.html;              # SPA fallback
}
location /api/v2/realtime/ {
  proxy_pass http://orbiteusd:8080;
  proxy_buffering off;                     # SSE
  proxy_read_timeout 1h;
}
location ~ ^/(api|mcp|health|\.well-known|oauth)/ {
  proxy_pass http://orbiteusd:8080;
  proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;
  proxy_set_header X-Forwarded-Proto $scheme;
  proxy_set_header Host $host;
}
location = /mcp {
  proxy_pass http://orbiteusd:8080;
  proxy_buffering off;                     # streamable HTTP
  proxy_read_timeout 1h;
}
```

`/metrics` is **not** proxied publicly; scrape `orbiteusd:8080/metrics`
on the internal network.

## Demo

`docker compose --env-file .env.host up --build -d` from this repository.

## Health

- `orbiteusd`: `/health/live`, `/health/ready` (db + redis).
