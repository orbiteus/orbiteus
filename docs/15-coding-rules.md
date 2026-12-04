# 15 — Coding rules

## Rust

### Must

- `cargo fmt` clean; `cargo clippy --workspace --all-targets -- -D warnings` clean.
- `#![forbid(unsafe_code)]` at the top of every `lib.rs` and `main.rs`.
- Library crates return `Result<T, CrateError>` with a `thiserror` enum.
  `anyhow` is allowed **only** in `crates/orbiteusd/src/main.rs`.
- HTTP handlers return `Result<impl IntoResponse, ApiError>`; `ApiError`
  (in `orbiteus-http`) converts to problem+json ([29-errors-observability.md](./29-errors-observability.md)).
- Async everywhere on I/O (Tokio). Never block: no `std::thread::sleep`,
  no sync file/network I/O in handlers. CPU-heavy work (argon2) goes to
  `tokio::task::spawn_blocking`.
- Persistence: **SeaORM** entities for object CRUD (ADR-0034). Values are
  bind parameters. Kernel tables may use SeaORM or `sqlx::query_as`.
  Bulk/`COPY` may use sqlx `QueryBuilder` with identifiers from the
  registry, quoted with `"…"`.
- Every handler that touches data receives `Principal` (extractor) and passes
  it down. No global "current user".
- Mutations: one SeaORM / sqlx transaction covering the write **and** the audit row
  **and** any outbox rows. Connector bulk sync is the one exception (one
  aggregated audit row per run, [27-connectors.md](./27-connectors.md)).
- Bulk writes (sync, imports): one multi-row statement per page via
  `QueryBuilder::push_values`, never a statement per row.
- Secrets in memory: `secrecy::SecretString`. Never log them.
- Public items have a one-line `///` doc comment stating the contract.

### Must not

- `unwrap()`, `expect()`, `panic!`, `todo!`, `unimplemented!` outside tests
  and `main` startup.
- `println!` / `eprintln!` (use `tracing`).
- `sqlx::query!` macros on `m_*` tables (they are dynamic).
- Global mutable statics. Shared state goes in `AppState` (`Arc`).
- Cross-crate cycles (see [14-repository-layout.md](./14-repository-layout.md)).

### AppState (single shape)

```rust
#[derive(Clone)]
pub struct AppState {
    pub cfg: Arc<Config>,
    pub db: sea_orm::DatabaseConnection,
    pub redis: redis::aio::ConnectionManager,
    pub registry: Arc<ModuleRegistry>,   // parsed modules
    pub rbac: Arc<RbacEngine>,
    pub actions: Arc<ActionRegistry>,
    pub connectors: Arc<ConnectorRegistry>,
    pub knowledge: Arc<KnowledgeService>,   // file store + embeddings client + search
    pub oidc: Option<Arc<OidcClient>>,      // None when ORB_OIDC_ISSUER is empty
}
```

### Principal (single shape)

```rust
pub struct Principal {
    pub user_id: Uuid,
    pub tenant_id: Uuid,
    pub actor: Actor,            // User | Ai | System
    pub auth: AuthMethod,        // Cookie | Bearer | Pat
    pub is_superadmin: bool,
    pub request_id: String,
}
```

## TypeScript

- `strict: true`, no `any` (use `unknown` + narrowing).
- Server data only via TanStack Query hooks in `features/<x>/api.ts`.
- Switches over unions end with a `never` exhaustiveness check.
- Imports at top of file; no dynamic imports except route-level `lazy`.
- Components: function components, named exports, one component per file
  in `components/`.
- No inline styles; Tailwind classes + `cn()` helper.

## Commits

Conventional Commits, scope = crate, module, or app:
`feat(orbiteus-rbac): evaluate record rules`, `feat(inbound): shortage action`,
`fix(orbiteus-web): refresh on 401`.

## Comments

Write comments only for constraints the code cannot show. Do not narrate.
