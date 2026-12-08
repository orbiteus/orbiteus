//! T23: draft_return_proposals groups by supplier; empty ⇒ inbound.no_shortages.

use orbiteus_actions::{ActionError, HandlerRegistry, ModuleCall, ModuleFn};
use orbiteus_core::{Actor, AuthMethod, Principal, new_id};
use orbiteus_modules::ModuleRegistry;
use orbiteus_rbac::PolicySet;
use orbiteus_store::migrate::{self, MigrationDirs};
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

fn database_url() -> String {
    std::env::var("DATABASE_URL")
        .or_else(|_| std::env::var("ORB_DATABASE_URL"))
        .expect("DATABASE_URL")
}
fn modules() -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../modules")
}

async fn setup() -> (PgPool, Uuid, ModuleRegistry) {
    let url = database_url();
    let pool = orbiteus_store::connect_sqlx(&url, 5).await.expect("sqlx");
    let registry = ModuleRegistry::load(&modules(), None).expect("reg");
    migrate::run(
        &pool,
        &MigrationDirs::from_crate_dir().with_modules(registry.migration_dirs()),
    )
    .await
    .expect("migrate");
    let tenant = new_id();
    sqlx::query("INSERT INTO kernel_tenants (id, slug, name) VALUES ($1,$2,$3)")
        .bind(tenant)
        .bind(format!("t{}", tenant.as_simple()))
        .bind("Acme")
        .execute(&pool)
        .await
        .expect("t");
    (pool, tenant, registry)
}

fn principal(tenant: Uuid) -> Principal {
    Principal {
        user_id: new_id(),
        tenant_id: tenant,
        actor: Actor::User,
        auth: AuthMethod::Cookie,
        is_superadmin: true,
        request_id: new_id().to_string(),
    }
}

#[tokio::test]
async fn draft_groups_by_supplier_empty_is_no_shortages() {
    let (pool, tenant, registry) = setup().await;
    let policies = PolicySet::from_registry(&registry).expect("pol");
    let roles = vec!["inbound.manager".into()];
    let p = principal(tenant);
    let handlers = HandlerRegistry::product();
    let fun = handlers.get("inbound.draft_return_proposals").expect("h");
    let sid = new_id();
    sqlx::query("INSERT INTO m_inbound_supplier (id, tenant_id, name) VALUES ($1,$2,'S')")
        .bind(sid)
        .bind(tenant)
        .execute(&pool)
        .await
        .expect("s");
    let did = new_id();
    sqlx::query(
        "INSERT INTO m_inbound_delivery (id, tenant_id, number, supplier_id, received_on, status) VALUES ($1,$2,'D1',$3,'2026-01-15','received')",
    )
    .bind(did)
    .bind(tenant)
    .bind(sid)
    .execute(&pool)
    .await
    .expect("d");

    let mut tx = pool.begin().await.expect("tx");
    let err = ModuleFn::invoke(
        fun.as_ref(),
        &mut tx,
        ModuleCall {
            pool: &pool,
            modules: &registry,
            policies: &policies,
            roles: &roles,
            principal: &p,
            params: &json!({}),
            input: &json!({ "delivery_id": did }),
            run_id: new_id(),
            action_id: "inbound.draft_return_proposals",
            llm: None,
        },
    )
    .await
    .expect_err("empty");
    match err {
        ActionError::Domain { code, .. } => assert_eq!(code, "inbound.no_shortages"),
        other => panic!("{other:?}"),
    }
    tx.rollback().await.ok();

    sqlx::query(
        "INSERT INTO m_inbound_shortage (id, tenant_id, delivery_id, supplier_id, received_on, sku, expected_qty, missing_qty) VALUES ($1,$2,$3,$4,'2026-01-15','A',1,1)",
    )
    .bind(new_id())
    .bind(tenant)
    .bind(did)
    .bind(sid)
    .execute(&pool)
    .await
    .expect("sh");
    sqlx::query(
        "INSERT INTO m_inbound_shortage (id, tenant_id, delivery_id, supplier_id, received_on, sku, expected_qty, missing_qty) VALUES ($1,$2,$3,$4,'2026-01-15','B',1,1)",
    )
    .bind(new_id())
    .bind(tenant)
    .bind(did)
    .bind(sid)
    .execute(&pool)
    .await
    .expect("sh2");

    let mut tx = pool.begin().await.expect("tx2");
    let out = ModuleFn::invoke(
        fun.as_ref(),
        &mut tx,
        ModuleCall {
            pool: &pool,
            modules: &registry,
            policies: &policies,
            roles: &roles,
            principal: &p,
            params: &json!({}),
            input: &json!({ "delivery_id": did }),
            run_id: new_id(),
            action_id: "inbound.draft_return_proposals",
            llm: None,
        },
    )
    .await
    .expect("ok");
    tx.commit().await.expect("c");
    let props = out.output["proposals"].as_array().expect("arr");
    assert_eq!(props.len(), 1);
    assert_eq!(props[0]["lines"].as_array().unwrap().len(), 2);
}
