# 11 — Deployment

**Docker Compose is how Orbiteus runs** — laptop, CI, and server. Copy the
repo, copy `.env.example` → `.env`, `docker compose up`. Do not document
“install Postgres/Redis/Node on the host” as the default.

Day 0: compose **db + redis** (tracker **D0**). Host ports **55432**
(Postgres) and **56379** (Redis); inside the network `db:5432` /
`redis:6379`. GA: full stack **T24** (`nginx`, `orbiteusd`, worker, web,
db, redis). Nginx is published on **18080** (HTTP) and **18443** (HTTPS) —
not **8080**, which collides with too many local tools. The kernel still
binds **8080 only inside the compose network**. Redis image **7.2-alpine**
([42](./42-licenses.md)).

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

File: `docker-compose.v2.yml`. Services: `nginx` (serves `orbiteus-web`
Vite `dist/` + reverse proxy), `orbiteusd`, `orbiteusd worker`,
`db`, `redis`. **No Python.**

Start order: `db`, `redis` healthy ⇒ `orbiteusd migrate` (one-shot service
`migrate` using the same image) ⇒ `orbiteusd serve` ⇒ `nginx`.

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

## Demo / GitHub

1.x demo stays on tags `v1.1.x` of the old tree. This repository’s demo uses
`docker compose` from tag `v2.0.0-rc.1` or later. Publish to GitHub via
`scripts/publish_github.sh` **after** the GitLab tag exists
(`ORBITEUS_GITHUB_REMOTE`, `ORBITEUS_GITHUB_REPO`).

## Health

- `orbiteusd`: `/health/live`, `/health/ready` (db + redis).
