//! T01 acceptance: env loading, secrets, identity.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use orbiteus_core::{Config, ConfigError, RuntimeEnv};

fn jwt() -> String {
    STANDARD.encode([0x11u8; 48])
}

fn secrets() -> String {
    STANDARD.encode([0x22u8; 32])
}

fn base_vars(toml: &Path) -> HashMap<String, String> {
    HashMap::from([
        ("ORB_PUBLIC_URL".into(), "http://localhost:8080".into()),
        (
            "ORB_DATABASE_URL".into(),
            "postgres://orbiteus:orbiteus@127.0.0.1:55432/orbiteus".into(),
        ),
        ("ORB_REDIS_URL".into(), "redis://127.0.0.1:56379/0".into()),
        ("ORB_JWT_SECRET".into(), jwt()),
        ("ORB_SECRETS_KEY".into(), secrets()),
        ("ORB_APP_TOML".into(), toml.display().to_string()),
    ])
}

fn write_toml(dir: &std::path::Path, body: &str) -> PathBuf {
    let path = dir.join("app.toml");
    fs::write(&path, body).expect("write app.toml");
    path
}

#[test]
fn missing_required_var_names_the_var() {
    let mut vars = HashMap::from([
        ("ORB_PUBLIC_URL".into(), "http://localhost:8080".into()),
        ("ORB_REDIS_URL".into(), "redis://127.0.0.1:56379/0".into()),
        ("ORB_JWT_SECRET".into(), jwt()),
        ("ORB_SECRETS_KEY".into(), secrets()),
        ("ORB_APP_NAME".into(), "Acme Ops".into()),
    ]);
    let err = Config::from_map(vars.clone()).expect_err("database url");
    assert!(
        matches!(err, ConfigError::MissingVar("ORB_DATABASE_URL")),
        "{err}"
    );

    vars.insert("ORB_DATABASE_URL".into(), "postgres://x".into());
    vars.remove("ORB_JWT_SECRET");
    let err = Config::from_map(vars).expect_err("jwt");
    assert!(
        matches!(err, ConfigError::MissingVar("ORB_JWT_SECRET")),
        "{err}"
    );
}

#[test]
fn secrets_key_must_be_32_decoded_bytes() {
    let dir = tempfile_dir();
    let toml = write_toml(&dir, "name = \"Acme Ops\"\nslug = \"acme-ops\"\n");
    let mut vars = base_vars(&toml);
    vars.insert("ORB_SECRETS_KEY".into(), STANDARD.encode([0x33u8; 16]));
    let err = Config::from_map(vars).expect_err("short key");
    match err {
        ConfigError::SecretsKeyLength { name, got } => {
            assert_eq!(name, "ORB_SECRETS_KEY");
            assert_eq!(got, 16);
        }
        other => panic!("{other}"),
    }
}

#[test]
fn app_name_overrides_toml_name() {
    let dir = tempfile_dir();
    let toml = write_toml(
        &dir,
        r#"
name = "From File"
slug = "from-file"
show_engine_badge = true
"#,
    );
    let mut vars = base_vars(&toml);
    vars.insert("ORB_APP_NAME".into(), "Acme Ops".into());
    vars.insert("ORB_APP_SLUG".into(), "acme-ops".into());
    vars.insert("ORB_SHOW_ENGINE_BADGE".into(), "false".into());
    let cfg = Config::from_map(vars).expect("config");
    assert_eq!(cfg.identity.name, "Acme Ops");
    assert_eq!(cfg.identity.slug, "acme-ops");
    assert!(!cfg.identity.show_engine_badge);
}

#[test]
fn sea_pool_defaults_to_quarter_of_sqlx() {
    let dir = tempfile_dir();
    let toml = write_toml(
        &dir,
        r#"
name = "From File"
slug = "from-file"
"#,
    );
    let mut vars = base_vars(&toml);
    vars.insert("ORB_DATABASE_MAX_CONNECTIONS".into(), "32".into());
    let cfg = Config::from_map(vars).expect("config");
    assert_eq!(cfg.sea_pool_size(), 8);
}

#[test]
fn production_without_toml_and_without_app_name_fails() {
    let missing = PathBuf::from("/tmp/orbiteus-missing-app-toml-does-not-exist.toml");
    let mut vars = base_vars(&missing);
    vars.insert("ORB_ENV".into(), "production".into());
    let err = Config::from_map(vars).expect_err("identity");
    assert!(matches!(err, ConfigError::MissingIdentity { .. }), "{err}");
    assert!(err.to_string().contains("ORB_APP_NAME"), "{err}");
}

#[test]
fn production_with_app_name_without_toml_ok() {
    let missing = PathBuf::from("/tmp/orbiteus-missing-app-toml-does-not-exist.toml");
    let mut vars = base_vars(&missing);
    vars.insert("ORB_ENV".into(), "production".into());
    vars.insert("ORB_APP_NAME".into(), "Acme Ops".into());
    let cfg = Config::from_map(vars).expect("config");
    assert_eq!(cfg.env, RuntimeEnv::Production);
    assert_eq!(cfg.identity.name, "Acme Ops");
    assert_eq!(cfg.identity.slug, "acme-ops");
    assert!(cfg.cookie_secure);
}

#[test]
fn jwt_secret_must_be_at_least_32_decoded_bytes() {
    let dir = tempfile_dir();
    let toml = write_toml(&dir, "name = \"Acme Ops\"\nslug = \"acme-ops\"\n");
    let mut vars = base_vars(&toml);
    vars.insert("ORB_JWT_SECRET".into(), STANDARD.encode([0x44u8; 16]));
    let err = Config::from_map(vars).expect_err("short jwt");
    match err {
        ConfigError::JwtSecretLength { name, got } => {
            assert_eq!(name, "ORB_JWT_SECRET");
            assert_eq!(got, 16);
        }
        other => panic!("{other}"),
    }
}

#[test]
fn smtp_requires_mail_from() {
    let dir = tempfile_dir();
    let toml = write_toml(&dir, "name = \"Acme Ops\"\nslug = \"acme-ops\"\n");
    let mut vars = base_vars(&toml);
    vars.insert(
        "ORB_SMTP_URL".into(),
        "smtps://u:p@smtp.example.com:465".into(),
    );
    let err = Config::from_map(vars).expect_err("mail from");
    assert!(
        matches!(err, ConfigError::MissingVar("ORB_MAIL_FROM")),
        "{err}"
    );
}

#[test]
fn embeddings_url_requires_model() {
    let dir = tempfile_dir();
    let toml = write_toml(&dir, "name = \"Acme Ops\"\nslug = \"acme-ops\"\n");
    let mut vars = base_vars(&toml);
    vars.insert(
        "ORB_EMBEDDINGS_URL".into(),
        "https://api.openai.com/v1".into(),
    );
    let err = Config::from_map(vars).expect_err("model");
    assert!(
        matches!(err, ConfigError::MissingVar("ORB_EMBEDDINGS_MODEL")),
        "{err}"
    );
}

#[test]
fn oidc_issuer_requires_client_fields() {
    let dir = tempfile_dir();
    let toml = write_toml(&dir, "name = \"Acme Ops\"\nslug = \"acme-ops\"\n");
    let mut vars = base_vars(&toml);
    vars.insert("ORB_OIDC_ISSUER".into(), "https://idp.example.com".into());
    let err = Config::from_map(vars).expect_err("oidc");
    assert!(
        matches!(err, ConfigError::MissingVar("ORB_OIDC_CLIENT_ID")),
        "{err}"
    );
}

#[test]
fn production_bootstrap_password_min_16() {
    let dir = tempfile_dir();
    let toml = write_toml(&dir, "name = \"Acme Ops\"\nslug = \"acme-ops\"\n");
    let mut vars = base_vars(&toml);
    vars.insert("ORB_ENV".into(), "production".into());
    vars.insert("ORB_BOOTSTRAP_PASSWORD".into(), "short".into());
    let err = Config::from_map(vars).expect_err("bootstrap");
    match err {
        ConfigError::InvalidValue { name, reason } => {
            assert_eq!(name, "ORB_BOOTSTRAP_PASSWORD");
            assert!(reason.contains("16"), "{reason}");
        }
        other => panic!("{other}"),
    }
}

#[test]
fn rate_limit_defaults_and_operator_override() {
    let dir = tempfile_dir();
    let toml = write_toml(&dir, "name = \"Acme Ops\"\nslug = \"acme-ops\"\n");
    let cfg = Config::from_map(base_vars(&toml)).expect("cfg");
    assert_eq!(cfg.rate_limits.user, 3000);
    assert_eq!(cfg.rate_limits.tenant, 30_000);
    assert_eq!(cfg.rate_limits.ip, 120);
    assert_eq!(cfg.rate_limits.window_secs, 60);
    let mut vars = base_vars(&toml);
    vars.insert("ORB_RATE_LIMIT_USER".into(), "3000".into());
    vars.insert("ORB_RATE_LIMIT_TENANT".into(), "30000".into());
    let fat = Config::from_map(vars).expect("fat");
    assert_eq!(fat.rate_limits.user, 3000);
    assert_eq!(fat.rate_limits.tenant, 30000);
    let mut zero = base_vars(&toml);
    zero.insert("ORB_RATE_LIMIT_USER".into(), "0".into());
    assert!(Config::from_map(zero).is_err());
}

#[test]
fn committed_app_toml_and_example_secrets_load() {
    let crate_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let root = crate_dir.join("../..");
    let toml = root.join("app.toml");
    let mut vars = base_vars(&toml);
    vars.insert(
        "ORB_JWT_SECRET".into(),
        "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA".into(),
    );
    vars.insert(
        "ORB_SECRETS_KEY".into(),
        "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=".into(),
    );
    let cfg = Config::from_map(vars).expect("repo app.toml");
    assert_eq!(cfg.identity.name, "Orbiteus");
    assert_eq!(cfg.identity.slug, "orbiteus");
    assert!(cfg.identity.show_engine_badge);
}

#[test]
fn demo_hint_is_off_unless_set() {
    let dir = tempfile_dir();
    let toml = write_toml(&dir, "name = \"Acme Ops\"\nslug = \"acme-ops\"\n");
    let cfg = Config::from_map(base_vars(&toml)).expect("cfg");
    assert!(!cfg.demo_hint);
    let mut vars = base_vars(&toml);
    vars.insert("ORB_DEMO_HINT".into(), "true".into());
    let on = Config::from_map(vars).expect("hint");
    assert!(on.demo_hint);
}

fn tempfile_dir() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("orbiteus-t01-{}", orbiteus_core::new_id()));
    fs::create_dir_all(&dir).expect("tmpdir");
    dir
}
