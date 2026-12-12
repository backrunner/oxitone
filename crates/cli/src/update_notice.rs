//! Zero-network, sub-millisecond cached update notice for interactive native CLI invocations.

use std::io::IsTerminal;
use std::path::PathBuf;

use serde::Deserialize;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CachedCheck {
    format_version: u32,
    latest_version: String,
}

fn cache_file_path() -> Option<PathBuf> {
    if let Ok(custom) = std::env::var("OXITONE_CACHE_DIR") {
        let trimmed = custom.trim();
        if !trimmed.is_empty() {
            return Some(PathBuf::from(trimmed).join("update-check.json"));
        }
    }
    let home = std::env::var_os("HOME")?;
    Some(
        PathBuf::from(home)
            .join(".cache")
            .join("oxitone")
            .join("update-check.json"),
    )
}

fn is_newer_semver(latest: &str, current: &str) -> bool {
    let parse_triplet = |s: &str| -> Option<(u64, u64, u64, bool)> {
        let (core, pre) = match s.trim().split_once('-') {
            Some((c, p)) => (c, !p.is_empty()),
            None => (s.trim(), false),
        };
        let mut parts = core.split('.');
        let major = parts.next()?.parse().ok()?;
        let minor = parts.next()?.parse().ok()?;
        let patch = parts.next()?.parse().ok()?;
        if parts.next().is_some() {
            return None;
        }
        Some((major, minor, patch, pre))
    };
    let Some((lmaj, lmin, lpat, lpre)) = parse_triplet(latest) else {
        return false;
    };
    let Some((cmaj, cmin, cpat, cpre)) = parse_triplet(current) else {
        return false;
    };
    match (lmaj, lmin, lpat).cmp(&(cmaj, cmin, cpat)) {
        std::cmp::Ordering::Greater => true,
        std::cmp::Ordering::Less => false,
        std::cmp::Ordering::Equal => !lpre && cpre,
    }
}

pub fn maybe_print_cached_notice() {
    if std::env::var("OXITONE_NO_UPDATE_CHECK").as_deref() == Ok("1") {
        return;
    }
    let forced = std::env::var("OXITONE_FORCE_UPDATE_CHECK").as_deref() == Ok("1");
    if !forced && (std::env::var_os("CI").is_some() || !std::io::stderr().is_terminal()) {
        return;
    }
    let Some(path) = cache_file_path() else {
        return;
    };
    let Ok(text) = std::fs::read_to_string(path) else {
        return;
    };
    let Ok(cached) = serde_json::from_str::<CachedCheck>(&text) else {
        return;
    };
    if cached.format_version != 1 {
        return;
    }
    let current = env!("CARGO_PKG_VERSION");
    if is_newer_semver(&cached.latest_version, current) {
        eprintln!(
            "Update available: oxitone {current} -> {} (run `oxitone upgrade`)",
            cached.latest_version
        );
    }
}
