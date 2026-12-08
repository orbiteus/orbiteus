//! Seeds insert required title fields (company.name is NOT NULL).

use orbiteus_core::new_id;
use orbiteus_modules::ModuleRegistry;
use orbiteus_store::migrate::{self, MigrationDirs};
use sqlx::PgPool;

fn modules() -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../modules")
}

#[sqlx::test(migrations = false)]
async fn seed_inserts_company_name(pool: PgPool) {
    let registry = ModuleRegistry::load(&modules(), None).expect("reg");
    migrate::run(
        &pool,
        &MigrationDirs::from_crate_dir().with_modules(registry.migration_dirs()),
    )
    .await
    .expect("migrate");
    let tenant = new_id();
    sqlx::query("INSERT INTO kernel_tenants (id, slug, name) VALUES ($1,'seed-co','S')")
        .bind(tenant)
        .execute(&pool)
        .await
        .expect("tenant");
    orbiteusd::seed::apply_for_tenant(&pool, &registry, tenant, false)
        .await
        .expect("seed");
    let name: String = sqlx::query_scalar(
        "SELECT name FROM m_base_company WHERE tenant_id = $1 AND source_id = 'self'",
    )
    .bind(tenant)
    .fetch_one(&pool)
    .await
    .expect("row");
    assert_eq!(name, "My company");
}

#[sqlx::test(migrations = false)]
async fn seed_demo_inserts_partners(pool: PgPool) {
    let registry = ModuleRegistry::load(&modules(), None).expect("reg");
    migrate::run(
        &pool,
        &MigrationDirs::from_crate_dir().with_modules(registry.migration_dirs()),
    )
    .await
    .expect("migrate");
    let tenant = new_id();
    sqlx::query("INSERT INTO kernel_tenants (id, slug, name) VALUES ($1,'seed-demo','S')")
        .bind(tenant)
        .execute(&pool)
        .await
        .expect("tenant");
    orbiteusd::seed::apply_for_tenant(&pool, &registry, tenant, true)
        .await
        .expect("seed");
    let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM m_base_partner WHERE tenant_id = $1")
        .bind(tenant)
        .fetch_one(&pool)
        .await
        .expect("partners");
    assert!(n >= 2, "demo partners, got {n}");
    let n_co: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM m_base_company WHERE tenant_id = $1")
        .bind(tenant)
        .fetch_one(&pool)
        .await
        .expect("companies");
    assert!(n_co >= 3, "self + demo companies, got {n_co}");
}
