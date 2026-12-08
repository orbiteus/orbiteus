<!-- LOCKED: README hero tagline — do not edit the following bold line without product-owner approval -->
**Orbiteus — A Full-Stack Development Framework for AI Agents. Build custom ERP, CRM & Business Tools in days not months. Start with 80% of the job done.**

Rust kernel (`orbiteusd`) + Vite SPA. **One product.** Python 1.x stays in git history of the old tree; this repository is Orbiteus.

## Run (Docker)

This is the default. Copy the project, copy env, compose up.

```bash
cp .env.example .env
./scripts/compose-host-env.sh
docker compose --env-file .env.host up --build -d
```

Open **http://127.0.0.1:18080** (HTTPS **18443**). Nginx is the public listener; do not bind the kernel to host **8080**.

Host data ports are **55432** (Postgres) and **56379** (Redis) so the stack can sit next to a 1.x instance on 5432/6379. Inside the compose network the services remain `db:5432`, `redis:6379`, and `orbiteusd:8080`.

`compose-host-env.sh` detects Docker Engine (or host) CPU/RAM, takes 80% of memory, and sizes `mem_limit`, Postgres `shared_buffers`, Redis `maxmemory`, sqlx/SeaORM pools, and Tokio workers. CPU is left un-capped per service so concurrent API traffic is not CFS-throttled.

Day 0: Postgres 16 + pgvector and Redis 7.2. Kernel and web images land in tracker **T24**. Until then:

```bash
docker compose ps
docker compose logs -f db redis
```

Tests against isolated ports:

```bash
docker compose -f docker-compose.test.yml up -d
# or docker-compose.v2.test.yml (same file, layout §14 name)
```

Rust kernel (T00 workspace):

```bash
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```

SPA (`orbiteus-web`, T20): Vite on **5173** proxies `/api`, `/mcp`, `/health`, `/oauth`, and `/.well-known` to `orbiteusd` on **8080**. Run the kernel, then:

```bash
pnpm --dir orbiteus-web install
pnpm --dir orbiteus-web dev
```

`pnpm --dir orbiteus-web gen:api` regenerates `src/shared/api/schema.ts` from `orbiteus-web/openapi.json` (snapshot of `/api/v2/openapi.json`). CI fails if that file drifts.

## Docs and board

| Start | File |
|-------|------|
| Agents | [`docs/pre-prompt.md`](docs/pre-prompt.md) |
| **Tick work here** | [`docs/44-implementation-tracker.md`](docs/44-implementation-tracker.md) |
| Task cards | [`docs/32-implementation-plan.md`](docs/32-implementation-plan.md) |
| Core workplace | [`docs/43-core-ship-set.md`](docs/43-core-ship-set.md) |

Greenfield: do not port 1.x Python/Mantine source.
