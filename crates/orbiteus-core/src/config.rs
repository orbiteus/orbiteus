//! `ORB_*` environment configuration (chapter 16).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::str::FromStr;

use secrecy::{ExposeSecret, SecretString};

use crate::envparse::{
    SecretKind, decode_secret, parse_bool, parse_positive_u32, parse_u32, parse_u64, split_csv,
};
use crate::error::ConfigError;
use crate::identity::{AppIdentity, identity_from_env_only, load_app_toml};

/// Runtime environment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuntimeEnv {
    /// Local / compose; may load `.env` in `orbiteusd`.
    Development,
    /// Refuses to start without instance identity.
    Production,
    /// Automated tests.
    Test,
}

impl FromStr for RuntimeEnv {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "development" => Ok(Self::Development),
            "production" => Ok(Self::Production),
            "test" => Ok(Self::Test),
            _ => Err(()),
        }
    }
}

/// Redis fixed-window limits (requests per `window_secs`). Defaults match [23].
#[derive(Debug, Clone)]
pub struct RateLimits {
    /// Unauthenticated requests per IP.
    pub ip: i64,
    /// `/auth/login` per email.
    pub login_email: i64,
    /// `/auth/login` per IP.
    pub login_ip: i64,
    /// Authenticated requests per user (cookie or PAT).
    pub user: i64,
    /// All authenticated requests per tenant.
    pub tenant: i64,
    /// `/mcp` tool calls per user.
    pub mcp_user: i64,
    /// Counter window.
    pub window_secs: i64,
}

impl RateLimits {
    fn from_vars(vars: &HashMap<String, String>) -> Result<Self, ConfigError> {
        let get = |name: &'static str| -> Option<String> {
            vars.get(name)
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
        };
        Ok(Self {
            ip: i64::from(parse_positive_u32(
                "ORB_RATE_LIMIT_IP",
                get("ORB_RATE_LIMIT_IP").as_deref(),
                120,
            )?),
            login_email: i64::from(parse_positive_u32(
                "ORB_RATE_LIMIT_LOGIN_EMAIL",
                get("ORB_RATE_LIMIT_LOGIN_EMAIL").as_deref(),
                10,
            )?),
            login_ip: i64::from(parse_positive_u32(
                "ORB_RATE_LIMIT_LOGIN_IP",
                get("ORB_RATE_LIMIT_LOGIN_IP").as_deref(),
                30,
            )?),
            user: i64::from(parse_positive_u32(
                "ORB_RATE_LIMIT_USER",
                get("ORB_RATE_LIMIT_USER").as_deref(),
                3000,
            )?),
            tenant: i64::from(parse_positive_u32(
                "ORB_RATE_LIMIT_TENANT",
                get("ORB_RATE_LIMIT_TENANT").as_deref(),
                30_000,
            )?),
            mcp_user: i64::from(parse_positive_u32(
                "ORB_RATE_LIMIT_MCP_USER",
                get("ORB_RATE_LIMIT_MCP_USER").as_deref(),
                120,
            )?),
            window_secs: i64::from(parse_positive_u32(
                "ORB_RATE_LIMIT_WINDOW_SECS",
                get("ORB_RATE_LIMIT_WINDOW_SECS").as_deref(),
                60,
            )?),
        })
    }
}

/// Optional OIDC (SSO) settings; `None` when `ORB_OIDC_ISSUER` is empty.
#[derive(Debug, Clone)]
pub struct OidcConfig {
    /// Issuer URL.
    pub issuer: String,
    /// Confidential client id.
    pub client_id: String,
    /// Confidential client secret.
    pub client_secret: SecretString,
    /// Tenant SSO users join.
    pub tenant_slug: String,
    /// Allowed email domains; empty = any.
    pub allowed_domains: Vec<String>,
    /// Create unknown users on first login.
    pub jit: bool,
    /// Roles granted to JIT users.
    pub default_roles: Vec<String>,
    /// Refresh lifetime for SSO sessions.
    pub session_ttl_secs: u64,
    /// Login button label.
    pub label: String,
}

/// Resolved kernel configuration.
#[derive(Debug, Clone)]
pub struct Config {
    /// `ORB_ENV`.
    pub env: RuntimeEnv,
    /// HTTP listen address.
    pub bind: String,
    /// Public base URL for cookies and OAuth redirects.
    pub public_url: String,
    /// Path of `app.toml`.
    pub app_toml_path: PathBuf,
    /// White-label identity.
    pub identity: AppIdentity,
    /// Postgres URL.
    pub database_url: String,
    /// SeaORM / sqlx pool size.
    pub database_max_connections: u32,
    /// SeaORM pool size (`0` = auto: max(4, sqlx/4)).
    pub database_sea_max_connections: u32,
    /// Redis URL.
    pub redis_url: String,
    /// JWT HS256 key (≥ 32 decoded bytes).
    pub jwt_secret: SecretString,
    /// Previous JWT key (verify only).
    pub jwt_secret_previous: Option<SecretString>,
    /// AES-256-GCM key (exactly 32 decoded bytes).
    pub secrets_key: SecretString,
    /// Previous secrets key (decrypt only).
    pub secrets_key_previous: Option<SecretString>,
    /// Module directory.
    pub modules_path: PathBuf,
    /// Enabled module names; `None` = all found.
    pub modules_enabled: Option<Vec<String>>,
    /// Default action timeout.
    pub action_timeout_ms: u64,
    /// Access JWT TTL.
    pub access_ttl_secs: u64,
    /// Refresh TTL.
    pub refresh_ttl_secs: u64,
    /// Cookie `Secure` flag.
    pub cookie_secure: bool,
    /// CORS origins; empty = same-origin only.
    pub cors_origins: Vec<String>,
    /// Redis rate limits.
    pub rate_limit_enabled: bool,
    /// When Redis is down, skip 429 (`true`) or reject (`false`). Production default `false`.
    pub rate_limit_fail_open: bool,
    /// Fixed-window buckets (chapter 23). Operator env, not per-module.
    pub rate_limits: RateLimits,
    /// Trusted proxy CIDRs.
    pub trusted_proxies: Vec<String>,
    /// SMTP URL; empty = log only.
    pub smtp_url: Option<String>,
    /// Mail From; required when SMTP is set.
    pub mail_from: Option<String>,
    /// `tracing` filter.
    pub log_level: String,
    /// OTLP endpoint; empty = off.
    pub otel_endpoint: Option<String>,
    /// Bootstrap admin email.
    pub bootstrap_email: Option<String>,
    /// Bootstrap admin password.
    pub bootstrap_password: Option<SecretString>,
    /// Tenant for bootstrap admin.
    pub bootstrap_tenant_slug: String,
    /// Public login card with bootstrap email/password. Demo instances only.
    pub demo_hint: bool,
    /// Upload volume.
    pub files_path: PathBuf,
    /// Max upload size.
    pub files_max_bytes: u64,
    /// Embeddings base URL.
    pub embeddings_url: Option<String>,
    /// Embeddings model; required when URL is set.
    pub embeddings_model: Option<String>,
    /// Embeddings API key.
    pub embeddings_api_key: Option<SecretString>,
    /// Send OpenAI `dimensions: 1024`.
    pub embeddings_send_dimensions: bool,
    /// Parallel ingest jobs.
    pub knowledge_concurrency: u32,
    /// Max agent run duration.
    pub agent_max_seconds: u64,
    /// SSO; `None` when issuer empty.
    pub oidc: Option<OidcConfig>,
}

impl Config {
    /// SeaORM pool (smaller than sqlx; object CRUD is not the hot path).
    pub fn sea_pool_size(&self) -> u32 {
        if self.database_sea_max_connections > 0 {
            self.database_sea_max_connections
        } else {
            (self.database_max_connections / 4)
                .max(4)
                .min(self.database_max_connections)
        }
    }

    /// Load from process environment.
    pub fn from_env() -> Result<Self, ConfigError> {
        Self::from_map(std::env::vars().collect())
    }

    /// Load from an explicit map (unit tests).
    pub fn from_map(vars: HashMap<String, String>) -> Result<Self, ConfigError> {
        let get = |name: &'static str| -> Option<String> {
            vars.get(name)
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
        };
        let require = |name: &'static str| -> Result<String, ConfigError> {
            get(name).ok_or(ConfigError::MissingVar(name))
        };

        let env = match get("ORB_ENV") {
            None => RuntimeEnv::Development,
            Some(s) => s.parse().map_err(|()| ConfigError::InvalidValue {
                name: "ORB_ENV",
                reason: format!("expected development|production|test, got {s}"),
            })?,
        };
        let bind = get("ORB_BIND").unwrap_or_else(|| "0.0.0.0:8080".into());
        let public_url = require("ORB_PUBLIC_URL")?;
        let app_toml_path =
            PathBuf::from(get("ORB_APP_TOML").unwrap_or_else(|| "./app.toml".into()));
        let identity = resolve_identity(&vars, &app_toml_path)?;

        let jwt_secret = decode_secret(
            &require("ORB_JWT_SECRET")?,
            "ORB_JWT_SECRET",
            SecretKind::Jwt,
        )?;
        let jwt_secret_previous = match get("ORB_JWT_SECRET_PREVIOUS") {
            None => None,
            Some(s) => Some(decode_secret(
                &s,
                "ORB_JWT_SECRET_PREVIOUS",
                SecretKind::Jwt,
            )?),
        };
        let secrets_key = decode_secret(
            &require("ORB_SECRETS_KEY")?,
            "ORB_SECRETS_KEY",
            SecretKind::Aes,
        )?;
        let secrets_key_previous = match get("ORB_SECRETS_KEY_PREVIOUS") {
            None => None,
            Some(s) => Some(decode_secret(
                &s,
                "ORB_SECRETS_KEY_PREVIOUS",
                SecretKind::Aes,
            )?),
        };

        let cookie_secure = match get("ORB_COOKIE_SECURE") {
            Some(s) => parse_bool("ORB_COOKIE_SECURE", &s)?,
            None => env == RuntimeEnv::Production,
        };

        let smtp_url = get("ORB_SMTP_URL");
        let mail_from = get("ORB_MAIL_FROM");
        if smtp_url.is_some() && mail_from.is_none() {
            return Err(ConfigError::MissingVar("ORB_MAIL_FROM"));
        }

        let embeddings_url = get("ORB_EMBEDDINGS_URL");
        let embeddings_model = get("ORB_EMBEDDINGS_MODEL");
        if embeddings_url.is_some() && embeddings_model.is_none() {
            return Err(ConfigError::MissingVar("ORB_EMBEDDINGS_MODEL"));
        }

        let bootstrap_password = get("ORB_BOOTSTRAP_PASSWORD").map(SecretString::from);
        if env == RuntimeEnv::Production
            && let Some(ref pw) = bootstrap_password
            && pw.expose_secret().len() < 16
        {
            return Err(ConfigError::InvalidValue {
                name: "ORB_BOOTSTRAP_PASSWORD",
                reason: "must be at least 16 characters in production".into(),
            });
        }

        Ok(Self {
            env,
            bind,
            public_url,
            app_toml_path,
            identity,
            database_url: require("ORB_DATABASE_URL")?,
            database_max_connections: parse_u32(
                "ORB_DATABASE_MAX_CONNECTIONS",
                get("ORB_DATABASE_MAX_CONNECTIONS").as_deref(),
                20,
            )?,
            database_sea_max_connections: parse_u32(
                "ORB_DATABASE_SEA_MAX_CONNECTIONS",
                get("ORB_DATABASE_SEA_MAX_CONNECTIONS").as_deref(),
                0,
            )?,
            redis_url: require("ORB_REDIS_URL")?,
            jwt_secret,
            jwt_secret_previous,
            secrets_key,
            secrets_key_previous,
            modules_path: PathBuf::from(
                get("ORB_MODULES_PATH").unwrap_or_else(|| "./modules".into()),
            ),
            modules_enabled: get("ORB_MODULES_ENABLED").map(|s| {
                s.split(',')
                    .map(|p| p.trim().to_string())
                    .filter(|p| !p.is_empty())
                    .collect()
            }),
            action_timeout_ms: parse_u64(
                "ORB_ACTION_TIMEOUT_MS",
                get("ORB_ACTION_TIMEOUT_MS").as_deref(),
                30_000,
            )?,
            access_ttl_secs: parse_u64(
                "ORB_ACCESS_TTL_SECS",
                get("ORB_ACCESS_TTL_SECS").as_deref(),
                900,
            )?,
            refresh_ttl_secs: parse_u64(
                "ORB_REFRESH_TTL_SECS",
                get("ORB_REFRESH_TTL_SECS").as_deref(),
                604_800,
            )?,
            cookie_secure,
            cors_origins: split_csv(get("ORB_CORS_ORIGINS")),
            rate_limit_enabled: match get("ORB_RATE_LIMIT_ENABLED") {
                Some(s) => parse_bool("ORB_RATE_LIMIT_ENABLED", &s)?,
                None => true,
            },
            rate_limit_fail_open: match get("ORB_RATE_LIMIT_FAIL_OPEN") {
                Some(s) => parse_bool("ORB_RATE_LIMIT_FAIL_OPEN", &s)?,
                None => env != RuntimeEnv::Production,
            },
            rate_limits: RateLimits::from_vars(&vars)?,
            trusted_proxies: {
                let v = split_csv(get("ORB_TRUSTED_PROXIES"));
                if v.is_empty() {
                    vec!["127.0.0.1/32".into(), "::1/128".into()]
                } else {
                    v
                }
            },
            smtp_url,
            mail_from,
            log_level: get("ORB_LOG_LEVEL").unwrap_or_else(|| "info".into()),
            otel_endpoint: get("ORB_OTEL_ENDPOINT"),
            bootstrap_email: get("ORB_BOOTSTRAP_EMAIL"),
            bootstrap_password,
            bootstrap_tenant_slug: get("ORB_BOOTSTRAP_TENANT_SLUG")
                .unwrap_or_else(|| "default".into()),
            demo_hint: match get("ORB_DEMO_HINT") {
                Some(s) => parse_bool("ORB_DEMO_HINT", &s)?,
                None => false,
            },
            files_path: PathBuf::from(
                get("ORB_FILES_PATH").unwrap_or_else(|| "/data/files".into()),
            ),
            files_max_bytes: parse_u64(
                "ORB_FILES_MAX_BYTES",
                get("ORB_FILES_MAX_BYTES").as_deref(),
                26_214_400,
            )?,
            embeddings_url,
            embeddings_model,
            embeddings_api_key: get("ORB_EMBEDDINGS_API_KEY").map(SecretString::from),
            embeddings_send_dimensions: match get("ORB_EMBEDDINGS_SEND_DIMENSIONS") {
                Some(s) => parse_bool("ORB_EMBEDDINGS_SEND_DIMENSIONS", &s)?,
                None => false,
            },
            knowledge_concurrency: parse_u32(
                "ORB_KNOWLEDGE_CONCURRENCY",
                get("ORB_KNOWLEDGE_CONCURRENCY").as_deref(),
                2,
            )?,
            agent_max_seconds: parse_u64(
                "ORB_AGENT_MAX_SECONDS",
                get("ORB_AGENT_MAX_SECONDS").as_deref(),
                600,
            )?,
            oidc: load_oidc(&vars)?,
        })
    }
}

fn resolve_identity(
    vars: &HashMap<String, String>,
    path: &Path,
) -> Result<AppIdentity, ConfigError> {
    let get = |name: &str| -> Option<String> {
        vars.get(name)
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
    };
    let name_override = get("ORB_APP_NAME");
    let slug_override = get("ORB_APP_SLUG");
    let badge_override = match get("ORB_SHOW_ENGINE_BADGE") {
        Some(s) => Some(parse_bool("ORB_SHOW_ENGINE_BADGE", &s)?),
        None => None,
    };
    match load_app_toml(path)? {
        Some(file) => file.resolve(name_override, slug_override, badge_override),
        None => match name_override {
            Some(name) => identity_from_env_only(name, slug_override, badge_override),
            None => Err(ConfigError::MissingIdentity {
                path: path.display().to_string(),
            }),
        },
    }
}

fn load_oidc(vars: &HashMap<String, String>) -> Result<Option<OidcConfig>, ConfigError> {
    let get = |name: &'static str| -> Option<String> {
        vars.get(name)
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
    };
    let Some(issuer) = get("ORB_OIDC_ISSUER") else {
        return Ok(None);
    };
    let require = |name: &'static str| get(name).ok_or(ConfigError::MissingVar(name));
    Ok(Some(OidcConfig {
        issuer,
        client_id: require("ORB_OIDC_CLIENT_ID")?,
        client_secret: SecretString::from(require("ORB_OIDC_CLIENT_SECRET")?),
        tenant_slug: require("ORB_OIDC_TENANT_SLUG")?,
        allowed_domains: split_csv(get("ORB_OIDC_ALLOWED_DOMAINS")),
        jit: match get("ORB_OIDC_JIT") {
            Some(s) => parse_bool("ORB_OIDC_JIT", &s)?,
            None => true,
        },
        default_roles: split_csv(get("ORB_OIDC_DEFAULT_ROLES")),
        session_ttl_secs: parse_u64(
            "ORB_OIDC_SESSION_TTL_SECS",
            get("ORB_OIDC_SESSION_TTL_SECS").as_deref(),
            43_200,
        )?,
        label: get("ORB_OIDC_LABEL").unwrap_or_else(|| "Sign in with SSO".into()),
    }))
}
