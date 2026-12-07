//! T16: rotate-secrets re-encrypts; previous key can then be removed.

use std::collections::HashMap;
use std::process::{Command, Stdio};

use orbiteus_core::{Config, new_id};
use orbiteus_store::migrate::{self, MigrationDirs};

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_orbiteusd")
}

fn jwt() -> String {
    "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA".into()
}

fn database_url() -> String {
    std::env::var("DATABASE_URL")
        .or_else(|_| std::env::var("ORB_DATABASE_URL"))
        .expect("DATABASE_URL")
}

#[tokio::test]
async fn rotate_secrets_reencrypts_then_old_key_unneeded() {
    let old_key = "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=";
    let new_key = "AQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQE=";
    let url = database_url();
    let pool = orbiteus_store::connect_sqlx(&url, 5).await.expect("sqlx");
    migrate::run(&pool, &MigrationDirs::from_crate_dir())
        .await
        .expect("migrate");
    let tenant = new_id();
    sqlx::query("INSERT INTO kernel_tenants (id, slug, name) VALUES ($1,$2,$3)")
        .bind(tenant)
        .bind(format!("t{}", tenant.as_simple()))
        .bind("Acme")
        .execute(&pool)
        .await
        .expect("tenant");
    let cfg_old = Config::from_map(HashMap::from([
        ("ORB_PUBLIC_URL".into(), "http://localhost:8080".into()),
        ("ORB_DATABASE_URL".into(), url.clone()),
        ("ORB_REDIS_URL".into(), "redis://127.0.0.1:6380/0".into()),
        ("ORB_JWT_SECRET".into(), jwt()),
        ("ORB_SECRETS_KEY".into(), old_key.into()),
        ("ORB_APP_NAME".into(), "Acme Ops".into()),
        ("ORB_ENV".into(), "test".into()),
    ]))
    .expect("old");
    let plain = br#"{"auth":{"type":"bearer","token":"rotate-me"}}"#;
    let blob = orbiteus_auth::crypto::encrypt(&cfg_old, plain).expect("enc");
    let id = new_id();
    sqlx::query(
        "INSERT INTO kernel_connector_instances (id, tenant_id, connector_type, name, config, secret_enc, enabled)
         VALUES ($1,$2,'http_json',$3,'{}',$4,true)",
    )
    .bind(id)
    .bind(tenant)
    .bind(format!("rot-{}", &id.as_simple().to_string()[..8]))
    .bind(&blob)
    .execute(&pool)
    .await
    .expect("row");

    let out = Command::new(bin())
        .env("ORB_DATABASE_URL", &url)
        .env("ORB_REDIS_URL", "redis://127.0.0.1:6380/0")
        .env("ORB_JWT_SECRET", jwt())
        .env("ORB_SECRETS_KEY", new_key)
        .env("ORB_SECRETS_KEY_PREVIOUS", old_key)
        .env("ORB_PUBLIC_URL", "http://localhost:8080")
        .env("ORB_APP_NAME", "Acme Ops")
        .env("ORB_ENV", "test")
        .arg("rotate-secrets")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .expect("run");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("re-encrypted"), "{stdout}");

    let stored: Vec<u8> =
        sqlx::query_scalar("SELECT secret_enc FROM kernel_connector_instances WHERE id = $1")
            .bind(id)
            .fetch_one(&pool)
            .await
            .expect("blob");
    let cfg_new = Config::from_map(HashMap::from([
        ("ORB_PUBLIC_URL".into(), "http://localhost:8080".into()),
        ("ORB_DATABASE_URL".into(), url),
        ("ORB_REDIS_URL".into(), "redis://127.0.0.1:6380/0".into()),
        ("ORB_JWT_SECRET".into(), jwt()),
        ("ORB_SECRETS_KEY".into(), new_key.into()),
        ("ORB_APP_NAME".into(), "Acme Ops".into()),
        ("ORB_ENV".into(), "test".into()),
    ]))
    .expect("new");
    let got = orbiteus_auth::crypto::decrypt(&cfg_new, &stored).expect("decrypt with new only");
    assert_eq!(got, plain);
}
