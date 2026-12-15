//! Launcher-side install of the companion mod.
//!
//! The companion is optional: nothing here ever runs on its own, only when the
//! player presses the button in Settings. That keeps the rule "no requests
//! home" intact — the single download below is a deliberate user action.
//!
//! The jar is fetched to a temporary file next to the mods folder, its manifest
//! is read to learn the version and only then is it moved into place, so a
//! dropped connection can never leave a half-written jar that Fabric would
//! refuse to load. Two jars with the same mod id kill the whole folder, so every
//! older copy is removed before the new one lands.

use std::path::{Path, PathBuf};

use oneclient_common::domain::ContentType;
use oneclient_common::paths;
use oneclient_content::packages::read_jar_manifest;
use oneclient_net::download_verified;

use crate::clusters::Cluster;
use crate::state::LauncherServices;

/// Fixed asset name of the `releases/latest` download: the version lives in the
/// manifest, so a version-free file name is what keeps updates free of
/// duplicate mod ids (see the crash rules in CLAUDE.md).
pub const COMPANION_FILE_NAME: &str = "remix-companion.jar";

/// The mod id inside the jar. Used to find older copies under a different name.
pub const COMPANION_MOD_ID: &str = "remix-companion";

/// Latest release asset. `releases/latest/download` redirects to the newest
/// published release, so no version index has to be kept anywhere.
pub const COMPANION_JAR_URL: &str =
    "https://github.com/linkure8888-lang/OneLauncher/releases/latest/download/remix-companion.jar";

/// Suffix of the staging file the download is written to before it is moved.
const STAGING_SUFFIX: &str = ".part";

/// What the launcher found in the cluster's mods folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CompanionState {
    NotInstalled,
    Installed { version: Option<String> },
}

/// Outcome of a successful [`install`] call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InstallOutcome {
    /// The newest release is already in place, nothing was touched.
    AlreadyCurrent { version: Option<String> },
    /// A new jar was moved in, possibly over an older one.
    Installed { version: Option<String> },
}

fn mods_dir(cluster: &Cluster) -> crate::LauncherResult<PathBuf> {
    Ok(paths::cluster_mods_dir(&cluster.folder_name)?.join(ContentType::Mod.folder_name()))
}

/// The installed companion, if any.
///
/// Older builds may sit under a versioned file name, so the manifest id decides
/// rather than the file name.
#[tracing::instrument(level = "debug", skip_all, fields(cluster_id = cluster.id))]
pub async fn state(cluster: &Cluster) -> CompanionState {
    let Ok(dir) = mods_dir(cluster) else {
        return CompanionState::NotInstalled;
    };

    match companion_jars(&dir).await.into_iter().next() {
        Some(path) => CompanionState::Installed {
            version: read_jar_manifest(&path).await.version,
        },
        None => CompanionState::NotInstalled,
    }
}

/// Every jar in the folder that claims to be the companion.
async fn companion_jars(dir: &Path) -> Vec<PathBuf> {
    let Ok(mut entries) = polyio::read_dir(dir).await else {
        return Vec::new();
    };

    let mut candidates = Vec::new();
    loop {
        match entries.next_entry().await {
            Ok(Some(entry)) => {
                let path = entry.path();
                if path.extension().is_some_and(|ext| ext == "jar") {
                    candidates.push(path);
                }
            }
            Ok(None) => break,
            Err(err) => {
                tracing::warn!(dir = %dir.display(), error = %err, "cannot scan the mods folder");
                return Vec::new();
            }
        }
    }

    let mut found = Vec::new();
    for path in candidates {
        let manifest = read_jar_manifest(&path).await;
        if manifest.mod_id.as_deref() == Some(COMPANION_MOD_ID) {
            found.push(path);
        }
    }

    found
}

/// Downloads the newest release and puts it into the cluster's mods folder.
///
/// Refuses while the game of that cluster is running: Minecraft keeps mod jars
/// open and a replace underneath it ends in `ZipException: invalid LOC header`.
#[tracing::instrument(level = "debug", skip(services), fields(cluster_id = cluster.id))]
pub async fn install(
    services: &LauncherServices,
    cluster: &Cluster,
    running: bool,
) -> crate::LauncherResult<InstallOutcome> {
    if running {
        return Err(crate::LauncherError::CompanionGameRunning);
    }

    let dir = mods_dir(cluster)?;
    polyio::create_dir_all(&dir).await?;

    // The staging file sits next to the final one on purpose: a rename across
    // volumes would degrade to a copy and lose the atomicity we rely on.
    let staged = dir.join(format!("{COMPANION_FILE_NAME}{STAGING_SUFFIX}"));
    let target = dir.join(COMPANION_FILE_NAME);

    let downloaded = download_verified(
        &services.requester,
        &services.events,
        COMPANION_JAR_URL,
        &staged,
        None,
        0,
        None,
    )
    .await;

    if let Err(err) = downloaded {
        remove_if_exists(&staged).await;
        return Err(err.into());
    }

    let fresh = read_jar_manifest(&staged).await;
    if fresh.mod_id.as_deref() != Some(COMPANION_MOD_ID) {
        remove_if_exists(&staged).await;
        return Err(crate::LauncherError::CompanionNotAMod);
    }

    let newest = fresh.version.clone();
    if let CompanionState::Installed { version } = state(cluster).await
        && same_version(version.as_deref(), newest.as_deref())
    {
        remove_if_exists(&staged).await;
        return Ok(InstallOutcome::AlreadyCurrent { version: newest });
    }

    for path in companion_jars(&dir).await {
        if path == staged {
            continue;
        }
        match polyio::remove_file(&path).await {
            Ok(()) => tracing::debug!(path = %path.display(), "removed an older companion jar"),
            Err(err) => {
                remove_if_exists(&staged).await;
                return Err(crate::LauncherError::CompanionInstall {
                    reason: format!("could not remove {}: {err}", path.display()),
                });
            }
        }
    }

    polyio::rename(&staged, &target).await?;

    Ok(InstallOutcome::Installed { version: newest })
}

/// Whether two manifest versions name the same release.
///
/// The build metadata after `+` is a SemVer detail the release tag does not
/// carry, so `1.0.0` and `1.0.0+build.7` are the same release. Without this the
/// launcher would re-download an identical jar on every press. A missing
/// version on either side counts as "cannot prove", which keeps the install.
fn same_version(installed: Option<&str>, released: Option<&str>) -> bool {
    let (Some(installed), Some(released)) = (installed, released) else {
        return false;
    };

    fn core(version: &str) -> &str {
        version.trim().split('+').next().unwrap_or_default()
    }

    let (installed, released) = (core(installed), core(released));
    !installed.is_empty() && installed.eq_ignore_ascii_case(released)
}

async fn remove_if_exists(path: &Path) {
    if let Err(err) = polyio::remove_file(path).await {
        tracing::debug!(path = %path.display(), error = %err, "staging file is gone");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn same(installed: &str, released: &str) -> bool {
        same_version(Some(installed), Some(released))
    }

    #[test]
    fn the_same_version_is_already_current() {
        assert!(same("1.0.0", "1.0.0"));
    }

    #[test]
    fn build_metadata_does_not_make_a_new_release() {
        // Gradle writes `1.0.0+build.7` into the manifest while the tag stays
        // `1.0.0`; treating those as different re-downloads the same jar forever
        assert!(same("1.0.0", "1.0.0+build.7"));
        assert!(same("1.0.0+build.7", "1.0.0"));
        assert!(same("1.0.0+build.7", "1.0.0+build.9"));
    }

    #[test]
    fn a_prerelease_is_not_the_release() {
        // Only `+` is stripped: everything after the dash is core SemVer, so a
        // beta build must still be replaced by the final one (and vice versa)
        assert!(!same("1.0.0-beta", "1.0.0"));
        assert!(!same("1.0.0", "1.0.0-beta"));
        assert!(!same("1.0.0-beta", "1.0.0-beta.2"));
    }

    #[test]
    fn a_prerelease_ignores_its_own_build_metadata() {
        assert!(same("1.0.0-beta", "1.0.0-beta+build.2"));
    }

    #[test]
    fn a_different_patch_version_is_a_new_release() {
        assert!(!same("1.0.0", "1.0.1"));
        assert!(!same("1.0.0", "1.1.0"));
    }

    #[test]
    fn a_missing_version_cannot_prove_the_jar_is_current() {
        // "Cannot prove" must keep the install: a manifest without a version is
        // no reason to skip an update
        assert!(!same_version(None, Some("1.0.0")));
        assert!(!same_version(Some("1.0.0"), None));
        assert!(!same_version(None, None));
    }

    #[test]
    fn a_blank_version_is_never_a_match() {
        assert!(!same("", ""));
        assert!(!same("", "1.0.0"));
        assert!(!same("   ", "   "));
        assert!(!same("   ", "1.0.0"));
        assert!(!same("+build.7", "+build.7"));
    }

    #[test]
    fn surrounding_whitespace_does_not_make_a_new_release() {
        assert!(same(" 1.0.0 ", "1.0.0"));
        assert!(same("1.0.0", "\t1.0.0\n"));
        assert!(same(" 1.0.0+build.7 ", "1.0.0"));
    }

    #[test]
    fn the_letter_case_of_a_version_does_not_matter() {
        // SemVer is case sensitive; the launcher only needs "same release", not
        // ordering, so a manifest that changed `RC` to `rc` must not re-download
        assert!(same("1.0.0-RC", "1.0.0-rc"));
        assert!(same("1.0.0-alpha", "1.0.0-ALPHA"));
    }
}
