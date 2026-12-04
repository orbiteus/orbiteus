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

fn tempfile_dir() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("orbiteus-t01-{}", orbiteus_core::new_id()));
    fs::create_dir_all(&dir).expect("tmpdir");
    dir
}
