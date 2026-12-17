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

/// Render effects the player can switch on for one instance.
///
/// They live in the mod's own config next to the game, not in the launcher's
/// settings: the mod has to read them too, and a second copy in the launcher
/// would drift. Everything not listed here is left exactly as the player found
/// it, so hand-edited configs survive.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Effects {
    /// Pulls the underwater fog wall back so the sea stays visible.
    pub clear_water: bool,
}

const EFFECT_CLEAR_WATER: &str = "clearWater";

fn companion_config_path(cluster: &Cluster) -> crate::LauncherResult<PathBuf> {
    Ok(
        paths::cluster_game_dir(&cluster.folder_name, cluster.is_isolated())?
            .join("config")
            .join("remix-companion.json"),
    )
}

/// Reads the effect switches, treating anything unreadable as all-off.
///
/// A missing file, a missing key and a broken file all mean "nothing was asked
/// for"; the player never loses a setting silently, because a file that fails to
/// parse is left untouched rather than rewritten.
pub async fn effects(cluster: &Cluster) -> Effects {
    let Ok(path) = companion_config_path(cluster) else {
        return Effects::default();
    };
    let Ok(raw) = polyio::read_to_string(&path).await else {
        return Effects::default();
    };
    let Ok(json) = serde_json::from_str::<serde_json::Value>(&raw) else {
        tracing::warn!(path = %path.display(), "companion config is not valid JSON, effects read as off");
        return Effects::default();
    };

    Effects {
        clear_water: json
            .get(EFFECT_CLEAR_WATER)
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false),
    }
}

/// Writes the switches, keeping every other key in the file.
///
/// The launcher and the mod both write this file, so it is read-modify-written
/// rather than replaced: replacing it would wipe the player's HUD layout.
pub async fn set_effects(cluster: &Cluster, effects: Effects) -> crate::LauncherResult<()> {
    let path = companion_config_path(cluster)?;

    let mut json = match polyio::read_to_string(&path).await {
        Ok(raw) => match serde_json::from_str::<serde_json::Value>(&raw) {
            Ok(json) => json,
            // Rewriting a broken file in place would discard whatever the
            // player had set by hand, so it is moved aside first and the new
            // one starts clean.
            Err(err) => {
                let aside = path.with_extension("json.broken");
                if let Err(rename_err) = polyio::rename(&path, &aside).await {
                    tracing::warn!(path = %path.display(), error = %rename_err, "could not move the broken companion config aside");
                } else {
                    tracing::warn!(aside = %aside.display(), error = %err, "companion config is not valid JSON, moved aside and starting a fresh one");
                }
                serde_json::Value::Object(serde_json::Map::new())
            }
        },
        Err(_) => serde_json::Value::Object(serde_json::Map::new()),
    };

    if !json.is_object() {
        json = serde_json::Value::Object(serde_json::Map::new());
    }
    if let Some(object) = json.as_object_mut() {
        object.insert(
            EFFECT_CLEAR_WATER.to_string(),
            serde_json::Value::Bool(effects.clear_water),
        );
    }

    if let Some(parent) = path.parent() {
        polyio::create_dir_all(parent).await?;
    }
    let body = serde_json::to_string_pretty(&json)?;
    polyio::write(&path, body.as_bytes()).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn same(installed: &str, released: &str) -> bool {
        same_version(Some(installed), Some(released))
    }

    /// Parses a config the way [`effects`] does, without touching the disk.
    fn effects_of(raw: &str) -> Effects {
        let Ok(json) = serde_json::from_str::<serde_json::Value>(raw) else {
            return Effects::default();
        };
        Effects {
            clear_water: json
                .get(EFFECT_CLEAR_WATER)
                .and_then(serde_json::Value::as_bool)
                .unwrap_or(false),
        }
    }

    #[test]
    fn effects_are_off_until_the_player_turns_them_on() {
        // The player must opt in: a fresh install never changes how the game looks
        assert_eq!(effects_of("{}"), Effects { clear_water: false });
        assert_eq!(
            effects_of(r#"{"showArmor": true}"#),
            Effects { clear_water: false }
        );
    }

    #[test]
    fn a_hand_written_true_turns_the_effect_on() {
        assert!(effects_of(r#"{"clearWater": true}"#).clear_water);
    }

    #[test]
    fn a_value_of_the_wrong_type_reads_as_off_instead_of_failing() {
        // A hand-edited config may say "true" or 1; neither may crash the page
        assert!(!effects_of(r#"{"clearWater": "true"}"#).clear_water);
        assert!(!effects_of(r#"{"clearWater": 1}"#).clear_water);
        assert!(!effects_of(r#"{"clearWater": null}"#).clear_water);
    }

    #[test]
    fn a_broken_config_reads_as_off_rather_than_failing() {
        assert_eq!(effects_of("{ this is not json"), Effects::default());
        assert_eq!(effects_of(""), Effects::default());
        assert_eq!(effects_of("[1, 2, 3]").clear_water, false);
    }

    #[test]
    fn writing_an_effect_keeps_the_rest_of_the_file() {
        // The mod and the launcher share this file; a write must not wipe the
        // player's HUD layout
        let mut json: serde_json::Value =
            serde_json::from_str(r#"{"showArmor": true, "language": "ru"}"#).unwrap();
        json.as_object_mut().unwrap().insert(
            EFFECT_CLEAR_WATER.to_string(),
            serde_json::Value::Bool(true),
        );

        assert_eq!(json["showArmor"], serde_json::Value::Bool(true));
        assert_eq!(json["language"], serde_json::Value::String("ru".into()));
        assert_eq!(json[EFFECT_CLEAR_WATER], serde_json::Value::Bool(true));
        assert!(effects_of(&json.to_string()).clear_water);
    }

    #[test]
    fn a_non_object_config_is_replaced_by_an_object() {
        let mut json: serde_json::Value = serde_json::from_str("[1, 2, 3]").unwrap();
        if !json.is_object() {
            json = serde_json::Value::Object(serde_json::Map::new());
        }
        json.as_object_mut().unwrap().insert(
            EFFECT_CLEAR_WATER.to_string(),
            serde_json::Value::Bool(true),
        );

        assert!(effects_of(&json.to_string()).clear_water);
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
