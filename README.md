<!-- LOCKED: README hero tagline — do not edit the following bold line without product-owner approval -->
**Orbiteus — A Full-Stack Development Framework for AI Agents. Build custom ERP, CRM & Business Tools in days not months. Start with 80% of the job done.**

This default branch is the **Rust kernel** (`orbiteusd`) + **Vite / React** SPA. **One product.**

The previous **Python + React** (FastAPI / Next) line is the branch [`v1-Python+React`](https://github.com/orbiteus/orbiteus/tree/v1-Python%2BReact) — not a second edition.

## Run (Docker)

```bash
cp .env.example .env
# Replace JWT / secrets / Redis password before any network other than localhost.
./scripts/compose-host-env.sh
docker compose --env-file .env.host up --build -d
```

Open **http://127.0.0.1:18080** (HTTPS **18443**). Log in with
`ORB_BOOTSTRAP_EMAIL` / `ORB_BOOTSTRAP_PASSWORD` from `.env`.

Nginx is the public listener. The kernel binds **8080 only inside Compose**.
Postgres **55432** and Redis **56379** are loopback-only so they do not clash
with another stack on 5432/6379. LAN bind: `ORB_HTTP_BIND=0.0.0.0`.

`compose-host-env.sh` sizes memory from Docker Engine (80%) and leaves CPU
uncapped so request traffic is not CFS-throttled.

```bash
docker compose --env-file .env.host ps
docker compose --env-file .env.host logs -f nginx orbiteusd
```

## Tests

```bash
docker compose -f docker-compose.test.yml up -d
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
pnpm --dir orbiteus-web test
```

SPA (`orbiteus-web`): Vite **5173** proxies `/api`, `/mcp`, `/health`, `/oauth`,
and `/.well-known` to `orbiteusd` on **8080**.

`pnpm --dir orbiteus-web gen:api` regenerates `src/shared/api/schema.ts` from
`orbiteus-web/openapi.json`. CI fails if that file drifts.

## Docs

| Start | File |
|-------|------|
| Agents / new contributors | [`docs/pre-prompt.md`](docs/pre-prompt.md) |
| Map | [`docs/README.md`](docs/README.md) |
| Env | [`docs/16-config-and-env.md`](docs/16-config-and-env.md) |
| Operations | [`docs/36-operations-runbook.md`](docs/36-operations-runbook.md) |
| Core workplace | [`docs/43-core-ship-set.md`](docs/43-core-ship-set.md) |

Do not add a Python runtime or generate screens from ORM metadata.
