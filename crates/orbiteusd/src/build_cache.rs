//! Cap local Cargo `target/` so debug artefacts cannot fill a laptop disk.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result};

/// Default cap when `ORB_BUILD_CACHE_MAX_GB` is unset.
pub const DEFAULT_MAX_GB: u64 = 3;

/// Outcome of a prune pass.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PruneReport {
    /// Bytes under `target/` before deletions.
    pub before_bytes: u64,
    /// Bytes after deletions.
    pub after_bytes: u64,
    /// Human steps taken (empty when already under the cap).
    pub actions: Vec<String>,
}

/// Parse `ORB_BUILD_CACHE_MAX_GB`. `0` disables pruning. Unset → [`DEFAULT_MAX_GB`].
pub fn max_bytes_from_env() -> Option<u64> {
    max_bytes_from_var(std::env::var("ORB_BUILD_CACHE_MAX_GB").ok().as_deref())
}

/// Parse a GB cap from an env-style string.
pub fn max_bytes_from_var(raw: Option<&str>) -> Option<u64> {
    let gib = 1024 * 1024 * 1024;
    let Some(s) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return Some(DEFAULT_MAX_GB.saturating_mul(gib));
    };
    let Ok(gb) = s.parse::<u64>() else {
        return Some(DEFAULT_MAX_GB.saturating_mul(gib));
    };
    if gb == 0 {
        return None;
    }
    Some(gb.clamp(1, 64).saturating_mul(gib))
}

/// Auto prune on `check`/`serve`/`migrate`/`worker` unless `ORB_BUILD_CACHE_AUTO` is off.
pub fn auto_enabled() -> bool {
    auto_from_var(std::env::var("ORB_BUILD_CACHE_AUTO").ok().as_deref())
}

fn auto_from_var(raw: Option<&str>) -> bool {
    match raw.map(str::trim).filter(|s| !s.is_empty()) {
        None => true,
        Some(s) => !matches!(s.to_ascii_lowercase().as_str(), "0" | "false" | "off" | "no"),
    }
}

fn is_cargo_target_dir(target: &Path) -> bool {
    let tag = target.join("CACHEDIR.TAG");
    if let Ok(s) = fs::read_to_string(&tag) {
        if s.to_ascii_lowercase().contains("cargo") {
            return true;
        }
    }
    target.join("debug").join("deps").is_dir() || target.join("release").join("deps").is_dir()
}

fn compile_in_progress(target: &Path) -> bool {
    target.join(".cargo-lock").is_file()
}

/// Workspace `target/` from cwd, `CARGO_TARGET_DIR`, or `--target-dir`.
pub fn resolve_target_dir(explicit: Option<&Path>) -> PathBuf {
    if let Some(p) = explicit {
        return p.to_path_buf();
    }
    if let Ok(dir) = std::env::var("CARGO_TARGET_DIR") {
        return PathBuf::from(dir);
    }
    find_workspace_root(Path::new("."))
        .unwrap_or_else(|| PathBuf::from("."))
        .join("target")
}

fn find_workspace_root(start: &Path) -> Option<PathBuf> {
    let mut cur = fs::canonicalize(start).unwrap_or_else(|_| start.to_path_buf());
    loop {
        let cargo = cur.join("Cargo.toml");
        if cargo.is_file()
            && fs::read_to_string(&cargo)
                .map(|s| s.contains("[workspace]"))
                .unwrap_or(false)
        {
            return Some(cur);
        }
        if !cur.pop() {
            return None;
        }
    }
}

/// Delete cache layers until `target/` is at or below `max_bytes`.
pub fn prune(target: &Path, max_bytes: u64) -> Result<PruneReport> {
    if !target.exists() {
        return Ok(PruneReport {
            before_bytes: 0,
            after_bytes: 0,
            actions: Vec::new(),
        });
    }
    if !is_cargo_target_dir(target) {
        return Ok(PruneReport {
            before_bytes: 0,
            after_bytes: 0,
            actions: Vec::new(),
        });
    }
    let before = directory_bytes(target);
    let mut actions = Vec::new();
    if before <= max_bytes {
        return Ok(PruneReport {
            before_bytes: before,
            after_bytes: before,
            actions,
        });
    }

    remove_named(target, "tmp", &mut actions)?;
    if directory_bytes(target) > max_bytes {
        remove_profile_subdir(target, "incremental", &mut actions)?;
    }
    if directory_bytes(target) > max_bytes {
        let debug = target.join("debug");
        if debug.is_dir() {
            fs::remove_dir_all(&debug).with_context(|| format!("remove {}", debug.display()))?;
            actions.push("removed target/debug".into());
        }
    }
    if directory_bytes(target) > max_bytes {
        fs::remove_dir_all(target).with_context(|| format!("remove {}", target.display()))?;
        actions.push("removed entire target/".into());
    }

    let after = if target.exists() {
        directory_bytes(target)
    } else {
        0
    };
    Ok(PruneReport {
        before_bytes: before,
        after_bytes: after,
        actions,
    })
}

fn remove_named(target: &Path, name: &str, actions: &mut Vec<String>) -> Result<()> {
    let p = target.join(name);
    if p.is_dir() {
        fs::remove_dir_all(&p).with_context(|| format!("remove {}", p.display()))?;
        actions.push(format!("removed target/{name}"));
    }
    Ok(())
}

fn remove_profile_subdir(target: &Path, name: &str, actions: &mut Vec<String>) -> Result<()> {
    let rd = match fs::read_dir(target) {
        Ok(rd) => rd,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e.into()),
    };
    for ent in rd {
        let ent = ent?;
        let sub = ent.path().join(name);
        if sub.is_dir() {
            fs::remove_dir_all(&sub).with_context(|| format!("remove {}", sub.display()))?;
            actions.push(format!(
                "removed target/{}/{}",
                ent.file_name().to_string_lossy(),
                name
            ));
        }
    }
    Ok(())
}

fn directory_bytes(path: &Path) -> u64 {
    if let Some(n) = du_sk_bytes(path) {
        return n;
    }
    walk_bytes(path)
}

fn du_sk_bytes(path: &Path) -> Option<u64> {
    let out = Command::new("du")
        .args(["-sk", &path.to_string_lossy()])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let line = String::from_utf8_lossy(&out.stdout);
    let kb: u64 = line.split_whitespace().next()?.parse().ok()?;
    Some(kb.saturating_mul(1024))
}

fn walk_bytes(path: &Path) -> u64 {
    let mut total: u64 = 0;
    let Ok(rd) = fs::read_dir(path) else {
        return 0;
    };
    for ent in rd.flatten() {
        let p = ent.path();
        let Ok(meta) = ent.metadata() else {
            continue;
        };
        if meta.file_type().is_symlink() {
            continue;
        }
        if meta.is_dir() {
            total = total.saturating_add(walk_bytes(&p));
        } else {
            total = total.saturating_add(meta.len());
        }
    }
    total
}

/// CLI entry. `ORB_BUILD_CACHE_MAX_GB=0` is a no-op.
pub fn run(explicit_target: Option<&Path>) -> Result<PruneReport> {
    let Some(max) = max_bytes_from_env() else {
        return Ok(PruneReport {
            before_bytes: 0,
            after_bytes: 0,
            actions: vec!["disabled (ORB_BUILD_CACHE_MAX_GB=0)".into()],
        });
    };
    let target = resolve_target_dir(explicit_target);
    prune(&target, max)
}

/// Best-effort cap enforcement. Never fails the kernel; skips an in-flight `rustc`.
pub fn maybe_prune_lifecycle() {
    if !auto_enabled() {
        return;
    }
    let Some(max) = max_bytes_from_env() else {
        return;
    };
    let target = resolve_target_dir(None);
    if compile_in_progress(&target) {
        tracing::debug!("build-cache: skip prune, cargo lock held");
        return;
    }
    match prune(&target, max) {
        Ok(report) if !report.actions.is_empty() => {
            tracing::info!(
                before = report.before_bytes,
                after = report.after_bytes,
                actions = ?report.actions,
                "build-cache pruned"
            );
        }
        Ok(_) => {}
        Err(e) => tracing::warn!(error = %e, "build-cache prune failed"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::File;
    use std::io::Write;

    fn cargo_tag(target: &Path) {
        fs::create_dir_all(target).expect("target");
        fs::write(
            target.join("CACHEDIR.TAG"),
            "Signature: 8a477f597d28d172789f06886806bc55\n# This file is a cache directory tag created by cargo.\n",
        )
        .expect("tag");
    }

    fn fill(dir: &Path, name: &str, bytes: usize) {
        fs::create_dir_all(dir).expect("dir");
        let mut f = File::create(dir.join(name)).expect("file");
        f.write_all(&vec![1u8; bytes]).expect("write");
        f.sync_all().expect("sync");
    }

    #[test]
    fn unset_cap_is_three_gib() {
        assert_eq!(max_bytes_from_var(None), Some(3 * 1024 * 1024 * 1024));
        assert_eq!(max_bytes_from_var(Some("0")), None);
        assert_eq!(max_bytes_from_var(Some("8")), Some(8 * 1024 * 1024 * 1024));
        assert_eq!(max_bytes_from_var(Some("1")), Some(1024 * 1024 * 1024));
    }

    #[test]
    fn auto_flag_defaults_on() {
        assert!(auto_from_var(None));
        assert!(auto_from_var(Some("1")));
        assert!(!auto_from_var(Some("0")));
        assert!(!auto_from_var(Some("false")));
    }

    #[test]
    fn refuses_non_cargo_directory() {
        let tmp = tempfile::tempdir().expect("tmp");
        let target = tmp.path().join("target");
        fill(&target, "photos.bin", 200_000);
        let report = prune(&target, 100).expect("prune");
        assert!(report.actions.is_empty(), "{:?}", report.actions);
        assert!(target.join("photos.bin").is_file());
    }

    #[test]
    fn under_cap_is_noop() {
        let tmp = tempfile::tempdir().expect("tmp");
        let target = tmp.path().join("target");
        cargo_tag(&target);
        fill(&target.join("debug"), "lib.rlib", 64);
        let report = prune(&target, 10 * 1024 * 1024).expect("prune");
        assert!(report.actions.is_empty(), "{:?}", report.actions);
        assert!(target.join("debug/lib.rlib").is_file());
    }

    #[test]
    fn over_cap_drops_incremental_then_debug() {
        let tmp = tempfile::tempdir().expect("tmp");
        let target = tmp.path().join("target");
        cargo_tag(&target);
        fill(
            &target.join("debug").join("incremental"),
            "chunk.bin",
            200_000,
        );
        fill(&target.join("debug"), "fat.bin", 200_000);
        fill(&target.join("release"), "keep.bin", 32);
        let report = prune(&target, 100_000).expect("prune");
        assert!(!report.actions.is_empty());
        assert!(
            !target.join("debug/incremental").exists() || !target.join("debug").exists(),
            "debug cache should shrink: {:?}",
            report.actions
        );
        assert!(
            target.join("release/keep.bin").is_file()
                || report.actions.iter().any(|a| a.contains("entire")),
            "{:?}",
            report.actions
        );
    }

    #[test]
    fn compile_lock_is_detected() {
        let tmp = tempfile::tempdir().expect("tmp");
        let target = tmp.path().join("target");
        cargo_tag(&target);
        fs::write(target.join(".cargo-lock"), b"").expect("lock");
        assert!(compile_in_progress(&target));
    }
}
