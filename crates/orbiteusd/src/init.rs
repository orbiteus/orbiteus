//! `orbiteusd init`.

use std::path::Path;

use anyhow::{Context, bail};

/// Write `app.toml`. Refuses to overwrite unless `force`.
pub fn run(path: &Path, name: &str, slug: Option<&str>, force: bool) -> anyhow::Result<()> {
    if path.exists() && !force {
        bail!(
            "{} already exists; pass --force to overwrite",
            path.display()
        );
    }
    let slug = slug
        .map(str::to_string)
        .unwrap_or_else(|| slug_from_name(name));
    validate_slug(&slug)?;
    if name.trim().is_empty() {
        bail!("--name must be non-empty");
    }
    let body = format!(
        "name = \"{}\"\nslug = \"{}\"\naccent = \"zinc\"\nshow_engine_badge = false\n",
        escape_toml(name),
        slug
    );
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent).with_context(|| parent.display().to_string())?;
    }
    std::fs::write(path, body).with_context(|| path.display().to_string())?;
    println!("wrote {}", path.display());
    Ok(())
}

fn escape_toml(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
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

pub(crate) fn validate_slug(slug: &str) -> anyhow::Result<()> {
    let ok = slug.len() >= 2
        && slug.len() <= 63
        && slug.chars().enumerate().all(|(i, c)| {
            if i == 0 {
                c.is_ascii_lowercase() || c.is_ascii_digit()
            } else {
                c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'
            }
        });
    if !ok {
        bail!("invalid tenant slug `{slug}` (expected ^[a-z0-9][a-z0-9-]{{1,62}}$)");
    }
    Ok(())
}
