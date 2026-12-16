//! Is there a newer Pelickan? Asks GitHub for the latest release of this
//! repository and compares its tag with the running version. One small
//! request; the app calls it at start and every few hours.

use serde::Deserialize;

/// The release API for this repository.
pub const LATEST_API: &str = "https://api.github.com/repos/drksci/pelickan/releases/latest";

/// The stable download address for an installer, which always points at the
/// newest release ([Desktop downloads](../../../docs/desktop-downloads.md)).
pub const DOWNLOAD_BASE: &str = "https://github.com/drksci/pelickan/releases/latest/download/";

/// A newer release that has the installer for this system attached.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Update {
    /// The new version, without the leading `v`.
    pub version: String,
    /// Where to get the installer for this system.
    pub url: String,
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
}

/// The installer file name for this system, or `None` where there is no
/// desktop installer (Linux, phones).
pub fn installer_name() -> Option<&'static str> {
    if cfg!(target_os = "macos") {
        Some("Pelickan-mac.dmg")
    } else if cfg!(target_os = "windows") {
        Some("Pelickan-windows-setup.exe")
    } else {
        None
    }
}

/// `1.2.3` or `v1.2.3` as numbers; anything after a `-` or `+` is ignored.
fn parse(v: &str) -> Option<(u64, u64, u64)> {
    let v = v.trim().trim_start_matches('v');
    let v = v.split(['-', '+']).next()?;
    let mut it = v.split('.').map(|p| p.parse::<u64>().ok());
    Some((
        it.next()??,
        it.next().flatten().unwrap_or(0),
        it.next().flatten().unwrap_or(0),
    ))
}

/// Whether `latest` is newer than `current`.
pub fn is_newer(latest: &str, current: &str) -> bool {
    matches!((parse(latest), parse(current)), (Some(l), Some(c)) if l > c)
}

/// Reads the release at `api` and returns it if it is newer than `current`
/// and already has `installer` attached (so nobody is sent to an installer
/// that is still being built).
pub async fn check_at(
    client: &reqwest::Client,
    api: &str,
    current: &str,
    installer: &str,
) -> Result<Option<Update>, String> {
    let resp = client
        .get(api)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| format!("update check failed: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("update check failed: HTTP {}", resp.status().as_u16()));
    }
    let r: Release = resp
        .json()
        .await
        .map_err(|e| format!("update check failed: {e}"))?;
    if r.draft || r.prerelease || !is_newer(&r.tag_name, current) {
        return Ok(None);
    }
    if !r.assets.iter().any(|a| a.name == installer) {
        return Ok(None);
    }
    Ok(Some(Update {
        version: r.tag_name.trim_start_matches('v').to_string(),
        url: format!("{DOWNLOAD_BASE}{installer}"),
    }))
}

/// Checks GitHub for a newer desktop release for this system.
pub async fn check(current: &str) -> Result<Option<Update>, String> {
    let Some(installer) = installer_name() else {
        return Ok(None);
    };
    check_at(&crate::fetch::client(), LATEST_API, current, installer).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_versions() {
        assert!(is_newer("v0.3.2", "0.3.1"));
        assert!(is_newer("v0.10.0", "0.9.9"));
        assert!(is_newer("1.0", "0.99.0"));
        assert!(!is_newer("v0.3.1", "0.3.1"));
        assert!(!is_newer("v0.3.0", "0.3.1"));
        assert!(!is_newer("nightly", "0.3.1"));
    }
}
