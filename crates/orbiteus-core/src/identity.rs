//! Instance identity from `app.toml` and `ORB_APP_*` (D73).

use std::path::Path;

use serde::Deserialize;

use crate::error::ConfigError;

/// White-label application identity (not tenant overlay).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppIdentity {
    /// Product name shown in chrome and mail.
    pub name: String,
    /// URL/MCP-stable slug `[a-z0-9-]{2,64}`.
    pub slug: String,
    /// Optional legal entity name.
    pub legal_name: Option<String>,
    /// Support inbox.
    pub support_email: Option<String>,
    /// Path to full logo (relative to repo or absolute).
    pub logo: Option<String>,
    /// Path to square mark.
    pub logo_mark: Option<String>,
    /// Path to favicon.
    pub favicon: Option<String>,
    /// shadcn accent token.
    pub accent: String,
    /// Show “Powered by Orbiteus” on login/welcome.
    pub show_engine_badge: bool,
}

#[derive(Debug, Deserialize)]
struct AppToml {
    name: String,
    slug: Option<String>,
    legal_name: Option<String>,
    support_email: Option<String>,
    logo: Option<String>,
    logo_mark: Option<String>,
    favicon: Option<String>,
    #[serde(default = "default_accent")]
    accent: String,
    #[serde(default)]
    show_engine_badge: bool,
}

fn default_accent() -> String {
    "zinc".into()
}

/// Load identity from `app.toml` if the file exists.
pub fn load_app_toml(path: &Path) -> Result<Option<AppTomlFile>, ConfigError> {
    match std::fs::read_to_string(path) {
        Ok(raw) => {
            let parsed: AppToml = toml::from_str(&raw).map_err(|e| ConfigError::IdentityParse {
                path: path.display().to_string(),
                reason: e.to_string(),
            })?;
            Ok(Some(AppTomlFile {
                parsed,
                path: path.display().to_string(),
            }))
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(ConfigError::IdentityIo {
            path: path.display().to_string(),
            source: e,
        }),
    }
}

/// Parsed `app.toml` plus its path.
pub struct AppTomlFile {
    parsed: AppToml,
    path: String,
}

impl AppTomlFile {
    /// Merge file values with env overrides into a resolved identity.
    pub fn resolve(
        self,
        name_override: Option<String>,
        slug_override: Option<String>,
        badge_override: Option<bool>,
    ) -> Result<AppIdentity, ConfigError> {
        let AppTomlFile { parsed, path } = self;
        let name = name_override.unwrap_or(parsed.name);
        let slug = match slug_override {
            Some(s) => s,
            None => parsed.slug.unwrap_or_else(|| slug_from_name(&name)),
        };
        validate_identity(&name, &slug, &path)?;
        Ok(AppIdentity {
            name,
            slug,
            legal_name: parsed.legal_name,
            support_email: parsed.support_email,
            logo: parsed.logo,
            logo_mark: parsed.logo_mark,
            favicon: parsed.favicon,
            accent: parsed.accent,
            show_engine_badge: badge_override.unwrap_or(parsed.show_engine_badge),
        })
    }
}

/// Identity when there is no file, only `ORB_APP_NAME`.
pub fn identity_from_env_only(
    name: String,
    slug_override: Option<String>,
    badge_override: Option<bool>,
) -> Result<AppIdentity, ConfigError> {
    let slug = slug_override.unwrap_or_else(|| slug_from_name(&name));
    validate_identity(&name, &slug, "ORB_APP_NAME")?;
    Ok(AppIdentity {
        name,
        slug,
        legal_name: None,
        support_email: None,
        logo: None,
        logo_mark: None,
        favicon: None,
        accent: default_accent(),
        show_engine_badge: badge_override.unwrap_or(false),
    })
}

fn slug_from_name(name: &str) -> String {
    let mut s: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    while s.contains("--") {
        s = s.replace("--", "-");
    }
    s.trim_matches('-').to_string()
}

fn validate_identity(name: &str, slug: &str, path: &str) -> Result<(), ConfigError> {
    if name.trim().is_empty() {
        return Err(ConfigError::IdentityParse {
            path: path.to_string(),
            reason: "name must be non-empty".into(),
        });
    }
    let ok = slug.len() >= 2
        && slug.len() <= 64
        && slug
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    if !ok {
        return Err(ConfigError::IdentityParse {
            path: path.to_string(),
            reason: format!("slug `{slug}` must match [a-z0-9-]{{2,64}}"),
        });
    }
    Ok(())
}
