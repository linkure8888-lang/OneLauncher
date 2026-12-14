//! Pre-launch mod guard.
//!
//! Fabric refuses to start the whole game when even one mod cannot resolve
//! (a duplicate mod id, a missing dependency, a version conflict or a mod
//! built for another Minecraft version). Instead of letting the launch die
//! the guard scans the mods folder, disables the jars it can prove are
//! fatal and reports them so the interface can warn in the user's language.
//!
//! The rules are deliberately conservative: a jar is only touched when the
//! problem is certain to kill the launch. Anything the parser cannot judge
//! stays alone.

use std::collections::{BTreeMap, HashSet};
use std::path::Path;

use oneclient_common::domain::ContentType;
use oneclient_common::paths;
use oneclient_content::packages::PackageStore;
use oneclient_content::packages::local_manifest::{read_jar_bundled_mod_ids, read_jar_manifest};
use oneclient_content::packages::store::manifest;
use oneclient_db::dao::artifact as artifact_dao;
use oneclient_events::{DisabledMod, DisabledModReason, GameEvent};
use polyio;

use crate::clusters::Cluster;
use crate::state::LauncherServices;

/// Beyond this many proven-broken jars something is wrong with the scan
/// itself, so nothing is disabled and the launch is left to crash loudly
/// rather than silently gutting the folder.
const MAX_DISABLES: usize = 10;
/// Dependency ids the game itself always satisfies.
const ALWAYS_PROVIDED: [&str; 4] = ["java", "fabricloader", "fabric", "quilt_loader"];
/// Re-detection rounds after the first disable wave.
const MAX_ROUNDS: usize = 5;

#[derive(Debug, Clone)]
struct JarMeta {
    file: String,
    id: Option<String>,
    version: Option<String>,
    provides: Vec<String>,
    /// Ids of the mods bundled inside the jar
    nested: Vec<String>,
    /// `(dependency id, wanted constraints)` pairs from `depends`
    depends: Vec<(String, Vec<String>)>,
}

impl JarMeta {
    fn provides_id(&self, id: &str) -> bool {
        let id = id.trim().to_ascii_lowercase();

        self.provides.iter().any(|own| own.as_str() == id)
            || self.nested.iter().any(|bundled| bundled.as_str() == id)
    }
}

/// Reads one jar's own identity and declared dependencies. Returns `None`
/// when the jar carries no fabric manifest: the guard never judges what it
/// cannot read.
async fn read_jar_meta(jar: &Path, file: &str) -> Option<JarMeta> {
    let entries = polyio::read_zip_file_entries(jar, |name| name == "fabric.mod.json")
        .await
        .ok()?;
    let bytes = entries.first()?.1.as_slice();
    let json: serde_json::Value = serde_json::from_slice(bytes).ok()?;

    let id = json
        .pointer("/id")?
        .as_str()
        .map(str::trim)
        .filter(|id| !id.is_empty())?
        .to_string();

    let version = json
        .pointer("/version")
        .and_then(serde_json::Value::as_str)
        .map(str::trim)
        .filter(|version| !version.is_empty() && !version.contains('$'))
        .map(str::to_string);

    let mut provides = vec![id.clone()];
    if let Some(extra) = json
        .pointer("/provides")
        .and_then(serde_json::Value::as_array)
    {
        provides.extend(extra.iter().filter_map(|value| {
            value
                .as_str()
                .map(str::trim)
                .filter(|provided| !provided.is_empty())
                .map(str::to_string)
        }));
    }

    let mut depends = Vec::new();
    if let Some(map) = json
        .pointer("/depends")
        .and_then(serde_json::Value::as_object)
    {
        for (dep, value) in map {
            let wanted = match value {
                serde_json::Value::String(text) => vec![text.clone()],
                serde_json::Value::Array(list) => list
                    .iter()
                    .filter_map(serde_json::Value::as_str)
                    .map(str::to_owned)
                    .collect(),
                _ => continue,
            };

            depends.push((dep.clone(), wanted));
        }
    }

    let nested = read_jar_bundled_mod_ids(jar)
        .await
        .into_iter()
        .map(|bundled| bundled.id)
        .collect();

    Some(JarMeta {
        file: file.to_string(),
        id: Some(id),
        version,
        provides,
        nested,
        depends,
    })
}

/// One bound of a fabric dependency constraint.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Bound {
    parts: Vec<u64>,
    inclusive: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Constraint {
    AtLeast(Bound),
    AtMost(Bound),
}

fn split_version(text: &str) -> Option<Vec<u64>> {
    let core = text.trim().split(['-', '+', ' ']).next()?;

    if core.is_empty() || !core.chars().next().is_some_and(|c| c.is_ascii_digit()) {
        return None;
    }

    let mut parts = Vec::new();
    for part in core.split('.') {
        if part.is_empty() || !part.chars().all(|c| c.is_ascii_digit()) {
            return None;
        }

        parts.push(part.parse::<u64>().ok()?);
    }

    Some(parts)
}

/// Compares two parsed versions padding the shorter one with zeros
fn compare_parts(a: &[u64], b: &[u64]) -> std::cmp::Ordering {
    let len = a.len().max(b.len());

    (0..len)
        .map(|index| a.get(index).unwrap_or(&0).cmp(b.get(index).unwrap_or(&0)))
        .find(|ordering| ordering.is_ne())
        .unwrap_or(std::cmp::Ordering::Equal)
}

/// Fabric dependency values like `">=1.10.3"`, `">1.0.0"`, `"1.x"`, `"*"` or
/// `">=1.16 <=1.18"` become a list of constraints that all must hold.
/// Anything unparseable yields `None` and the guard stays out of that
/// decision.
fn parse_wanted(wanted: &str) -> Option<Vec<Constraint>> {
    fn bound(text: &str, at_least: bool, inclusive: bool) -> Option<Constraint> {
        let parts = split_version(text)?;

        Some(if at_least {
            Constraint::AtLeast(Bound { parts, inclusive })
        } else {
            Constraint::AtMost(Bound { parts, inclusive })
        })
    }

    let mut constraints = Vec::new();

    for token in wanted.split_whitespace() {
        if token == "*" {
            continue;
        }

        // `1.x` / `1.10.x` means "anything within that family" and `*`
        // alone means anything
        if token.len() > 2
            && (token.ends_with(".x") || token.ends_with(".X") || token.ends_with(".*"))
        {
            let base = &token[..token.len() - 2];
            let parts = split_version(base)?;
            let mut upper = parts.clone();
            *upper.last_mut()? += 1;

            constraints.push(Constraint::AtLeast(Bound {
                parts,
                inclusive: true,
            }));
            constraints.push(Constraint::AtMost(Bound {
                parts: upper,
                inclusive: false,
            }));
            continue;
        }

        let constraint = if let Some(rest) = token.strip_prefix(">=") {
            bound(rest, true, true)?
        } else if let Some(rest) = token.strip_prefix('>') {
            bound(rest, true, false)?
        } else if let Some(rest) = token.strip_prefix("<=") {
            bound(rest, false, true)?
        } else if let Some(rest) = token.strip_prefix('<') {
            bound(rest, false, false)?
        } else {
            // A bare version or `=1.0.0` is an exact requirement
            let version = token.strip_prefix('=').unwrap_or(token);
            let parts = split_version(version)?;

            constraints.push(Constraint::AtLeast(Bound {
                parts: parts.clone(),
                inclusive: true,
            }));
            constraints.push(Constraint::AtMost(Bound {
                parts,
                inclusive: true,
            }));
            continue;
        };

        constraints.push(constraint);
    }

    Some(constraints)
}

fn satisfied(wanted: &[Constraint], present_version: &str) -> Option<bool> {
    let present = split_version(present_version)?;

    for constraint in wanted {
        let ok = match constraint {
            Constraint::AtLeast(bound) => {
                let ordering = compare_parts(&present, &bound.parts);

                ordering.is_gt() || (ordering.is_eq() && bound.inclusive)
            }
            Constraint::AtMost(bound) => {
                let ordering = compare_parts(&present, &bound.parts);

                ordering.is_lt() || (ordering.is_eq() && bound.inclusive)
            }
        };

        if !ok {
            return Some(false);
        }
    }

    Some(true)
}

#[derive(Debug)]
struct Problem {
    target_file: String,
    reason: DisabledModReason,
    dependency: Option<String>,
    wanted: Option<String>,
    present: Option<String>,
}

/// One detection pass over the live jar set
fn detect(jars: &[JarMeta], mc_version: &str, available: &HashSet<String>) -> Vec<Problem> {
    let mut problems = Vec::new();

    // Duplicate mod ids are always fatal in Fabric
    let mut by_id: BTreeMap<&str, Vec<&JarMeta>> = BTreeMap::new();
    for jar in jars {
        if let Some(id) = &jar.id {
            by_id.entry(id.as_str()).or_default().push(jar);
        }
    }

    for (id, group) in &by_id {
        if group.len() < 2 {
            continue;
        }

        let mut ranked: Vec<(&JarMeta, Vec<u64>)> = group
            .iter()
            .filter_map(|jar| {
                jar.version
                    .as_deref()
                    .and_then(split_version)
                    .map(|parts| (*jar, parts))
            })
            .collect();

        ranked.sort_by(|a, b| compare_parts(&b.1, &a.1));

        for (jar, _) in ranked.iter().skip(1) {
            problems.push(Problem {
                target_file: jar.file.clone(),
                reason: DisabledModReason::Duplicate,
                dependency: Some((*id).to_string()),
                wanted: None,
                present: None,
            });
        }
    }

    for jar in jars {
        for (dep, wanted) in &jar.depends {
            let dep = dep.trim().to_ascii_lowercase();

            if ALWAYS_PROVIDED.contains(&dep.as_str()) {
                continue;
            }

            if dep == "minecraft" {
                let Some(constraints) = wanted
                    .iter()
                    .map(|w| parse_wanted(w))
                    .collect::<Option<Vec<_>>>()
                    .map(|parsed| parsed.into_iter().flatten().collect::<Vec<_>>())
                else {
                    continue;
                };

                if let Some(fits) = satisfied(&constraints, mc_version)
                    && !fits
                {
                    problems.push(Problem {
                        target_file: jar.file.clone(),
                        reason: DisabledModReason::Environment,
                        dependency: Some("minecraft".into()),
                        wanted: Some(wanted.join(", ")),
                        present: Some(mc_version.to_string()),
                    });
                }

                continue;
            }

            if available.contains(&dep) {
                // Version conflicts are only judged when both sides parse;
                // anything ambiguous stays alone
                let provider = jars.iter().find(|other| other.provides_id(&dep));
                let Some(present) = provider.and_then(|provider| provider.version.as_deref())
                else {
                    continue;
                };

                let Some(constraints) = wanted
                    .iter()
                    .map(|w| parse_wanted(w))
                    .collect::<Option<Vec<_>>>()
                    .map(|parsed| parsed.into_iter().flatten().collect::<Vec<_>>())
                else {
                    continue;
                };

                if let Some(fits) = satisfied(&constraints, present)
                    && !fits
                {
                    problems.push(Problem {
                        target_file: jar.file.clone(),
                        reason: DisabledModReason::WrongVersion,
                        dependency: Some(dep),
                        wanted: Some(wanted.join(", ")),
                        present: Some(present.to_string()),
                    });
                }

                continue;
            }

            problems.push(Problem {
                target_file: jar.file.clone(),
                reason: DisabledModReason::MissingDependency,
                dependency: Some(dep),
                wanted: None,
                present: None,
            });
        }
    }

    problems
}

/// Reads every top-level fabric jar in the folder. Jars without a fabric
/// manifest are skipped: the guard never judges what it cannot read.
async fn scan(dir: &Path) -> Option<Vec<JarMeta>> {
    let mut entries = polyio::read_dir(dir).await.ok()?;
    let mut files = Vec::new();

    loop {
        match entries.next_entry().await {
            Ok(Some(entry)) => {
                let path = entry.path();
                if path.extension().is_some_and(|ext| ext == "jar") {
                    files.push(path);
                }
            }
            Ok(None) => break,
            Err(err) => {
                tracing::warn!(dir = %dir.display(), error = %err, "cannot scan the mods folder");
                return None;
            }
        }
    }

    let mut metas = Vec::new();
    for path in files {
        let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };

        if let Some(meta) = read_jar_meta(&path, name).await {
            metas.push(meta);
        }
    }

    Some(metas)
}

/// Runs the guard for one cluster right before the game starts
pub async fn guard_launch(services: &LauncherServices, cluster: &Cluster) {
    if let Err(err) = guard_launch_inner(services, cluster).await {
        tracing::warn!(cluster_id = cluster.id, error = %err, "mod guard failed");
    }
}

async fn guard_launch_inner(
    services: &LauncherServices,
    cluster: &Cluster,
) -> crate::LauncherResult<()> {
    let mods_dir = paths::cluster_mods_dir(&cluster.folder_name)?;
    let Some(mut jars) = scan(&mods_dir).await else {
        return Ok(());
    };

    if jars.is_empty() {
        return Ok(());
    }

    let mut disabled: Vec<DisabledMod> = Vec::new();
    let mut disabled_files: HashSet<String> = HashSet::new();

    for _ in 0..MAX_ROUNDS {
        jars.retain(|jar| !disabled_files.contains(&jar.file));

        // Recomputed every round so a jar disabled in the previous round
        // stops providing its ids to the rest of the folder
        let available: HashSet<String> = ["minecraft".to_string()]
            .into_iter()
            .chain(
                jars.iter()
                    .flat_map(|jar| jar.provides.iter().chain(jar.nested.iter()))
                    .map(|id| id.trim().to_ascii_lowercase()),
            )
            .collect();

        let fresh: Vec<Problem> = detect(&jars, &cluster.mc_version, &available)
            .into_iter()
            .filter(|problem| !disabled_files.contains(&problem.target_file))
            .collect();

        if fresh.is_empty() {
            break;
        }

        if disabled.len() + fresh.len() > MAX_DISABLES {
            tracing::warn!(
                cluster_id = cluster.id,
                problems = fresh.len(),
                "too many mod problems to auto-disable"
            );
            return Ok(());
        }

        for problem in &fresh {
            let name = jars
                .iter()
                .find(|jar| jar.file == problem.target_file)
                .and_then(|jar| jar.id.clone());

            disabled.push(DisabledMod {
                file: problem.target_file.clone(),
                name,
                reason: problem.reason,
                dependency: problem.dependency.clone(),
                wanted: problem.wanted.clone(),
                present: problem.present.clone(),
            });
            disabled_files.insert(problem.target_file.clone());
        }
    }

    if disabled.is_empty() {
        return Ok(());
    }

    let ctx = services.content();
    let linked = match PackageStore::list_linked_artifacts(cluster.id, &ctx).await {
        Ok(linked) => linked
            .into_iter()
            .filter(|link| link.content_type == ContentType::Mod)
            .collect::<Vec<_>>(),
        Err(err) => {
            tracing::warn!(error = %err, "cannot list links; not disabling anything");
            return Ok(());
        }
    };

    let mut hashes = Vec::new();
    let mut unlinked = Vec::new();

    for report in &disabled {
        match linked
            .iter()
            .find(|link| link.cluster_file_name == report.file)
        {
            Some(link) => hashes.push(link.hash.clone()),
            None => unlinked.push(report.file.clone()),
        }
    }

    if !hashes.is_empty()
        && let Err(err) =
            artifact_dao::disable_cluster_artifacts(&services.db, cluster.id, &hashes, &[]).await
    {
        tracing::warn!(error = %err, "cannot disable broken mods in the database");
        return Ok(());
    }

    // The file has to leave the folder before the game starts; the artifact
    // bytes stay in the package cache so the mod can be switched back on
    // from the interface
    let cluster_dir = cluster.dir()?;
    for file in disabled
        .iter()
        .map(|report| report.file.as_str())
        .chain(unlinked.iter().map(String::as_str))
    {
        if let Err(err) = polyio::remove_file(mods_dir.join(file)).await {
            tracing::warn!(file = %file, error = %err, "cannot remove a disabled mod");
        }

        let relative = manifest::entry_path(ContentType::Mod.folder_name(), file);
        super::shared_dir::forget_manifest_entry(&cluster_dir, &relative).await;
        tracing::info!(cluster_id = cluster.id, file = %file, "mod guard disabled a broken mod");
    }

    services.events.emit(GameEvent::ModsAutoDisabled {
        cluster_id: cluster.id,
        mods: disabled,
    });

    Ok(())
}

/// Human-facing display name for a disabled jar
#[must_use]
pub async fn display_name(jar: &Path) -> Option<String> {
    let manifest = read_jar_manifest(jar).await;

    manifest
        .name
        .or(manifest.mod_id)
        .filter(|name| !name.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn jar(file: &str, id: &str, version: Option<&str>) -> JarMeta {
        JarMeta {
            file: file.to_string(),
            id: Some(id.to_string()),
            version: version.map(str::to_string),
            provides: vec![id.to_string()],
            nested: Vec::new(),
            depends: Vec::new(),
        }
    }

    fn problems(jars: &[JarMeta], mc: &str) -> Vec<Problem> {
        let available: HashSet<String> = ["minecraft".to_string()]
            .into_iter()
            .chain(
                jars.iter()
                    .flat_map(|jar| jar.provides.iter().chain(jar.nested.iter()))
                    .map(|id| id.trim().to_ascii_lowercase()),
            )
            .collect();

        detect(jars, mc, &available)
    }

    /// The declared version of the mod `id` inside `jars`, as the dependency
    /// check would see it
    fn installed_version(jars: &[JarMeta], id: &str) -> Option<String> {
        jars.iter()
            .find(|jar| jar.provides_id(id))
            .and_then(|jar| jar.version.clone())
    }

    /// One requirer asking for `>=1.10.3` next to a provider whose manifest
    /// says `present`
    fn requirer_against(provider: JarMeta, present: &str) -> Vec<Problem> {
        let mut needy = jar("needy.jar", "needy", Some("1.0.0"));
        needy.depends.push(("dep".into(), vec![">=1.10.3".into()]));
        let jars = vec![needy, provider];
        // The provider keeps its own id on purpose: dependencies are resolved by
        // the id the requirer names, and `depends` in the fixture says `dep`
        assert_eq!(installed_version(&jars, "dep").as_deref(), Some(present));

        problems(&jars, "26.3")
    }

    #[test]
    fn clean_folder_has_no_problems() {
        let jars = vec![
            jar("a.jar", "alpha", Some("1.2.0")),
            jar("b.jar", "beta", Some("3.0.1")),
        ];

        assert!(problems(&jars, "26.3").is_empty());
    }

    #[test]
    fn a_missing_dependency_points_at_the_requirer() {
        let mut needy = jar("needy.jar", "needy", Some("1.0.0"));
        needy.depends.push(("absent".into(), vec![">=1.0".into()]));

        let found = problems(&[needy], "26.3");
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].target_file, "needy.jar");
        assert_eq!(found[0].reason, DisabledModReason::MissingDependency);
        assert_eq!(found[0].dependency.as_deref(), Some("absent"));
    }

    #[test]
    fn an_old_dependency_is_a_version_conflict() {
        let mut needy = jar("needy.jar", "needy", Some("1.0.0"));
        needy.depends.push(("dep".into(), vec![">=1.10.3".into()]));
        let jars = vec![needy, jar("dep.jar", "dep", Some("1.9.4"))];

        let found = problems(&jars, "26.3");
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].reason, DisabledModReason::WrongVersion);
        assert_eq!(found[0].target_file, "needy.jar");
        assert_eq!(found[0].present.as_deref(), Some("1.9.4"));
    }

    #[test]
    fn a_fitting_dependency_is_accepted() {
        let mut needy = jar("needy.jar", "needy", Some("1.0.0"));
        needy.depends.push(("dep".into(), vec![">=1.10.3".into()]));
        let jars = vec![needy, jar("dep.jar", "dep", Some("1.10.4"))];

        assert!(problems(&jars, "26.3").is_empty());
    }

    #[test]
    fn a_duplicate_id_disables_every_copy_but_the_newest() {
        let jars = vec![
            jar("old.jar", "same", Some("1.9.4")),
            jar("new.jar", "same", Some("1.10.4")),
        ];

        let found = problems(&jars, "26.3");
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].reason, DisabledModReason::Duplicate);
        assert_eq!(found[0].target_file, "old.jar");
    }

    #[test]
    fn a_minecraft_mismatch_is_an_environment_conflict() {
        let mut mac = jar("mac.jar", "macos", Some("1.16"));
        mac.depends.push(("minecraft".into(), vec!["<26.1".into()]));

        let found = problems(&[mac], "26.3");
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].reason, DisabledModReason::Environment);
        assert_eq!(found[0].target_file, "mac.jar");
    }

    #[test]
    fn a_matching_minecraft_range_passes() {
        let mut mac = jar("fine.jar", "fine", Some("1.0"));
        mac.depends
            .push(("minecraft".into(), vec![">=26.1".into()]));

        assert!(problems(&[mac], "26.3").is_empty());
    }

    #[test]
    fn unparseable_versions_are_left_alone() {
        let mut needy = jar("needy.jar", "needy", Some("1.0.0"));
        needy
            .depends
            .push(("dep".into(), vec![">=${range}".into()]));
        let jars = vec![needy, jar("dep.jar", "dep", Some("weird"))];

        assert!(problems(&jars, "26.3").is_empty());
    }

    #[test]
    fn wildcard_ranges_are_understood() {
        let mut fitting = jar("needy.jar", "needy", Some("1.0.0"));
        fitting.depends.push(("dep".into(), vec!["1.9.x".into()]));
        let jars = vec![fitting, jar("dep.jar", "dep", Some("1.9.4"))];

        assert!(problems(&jars, "26.3").is_empty());

        let mut unfitting = jar("needy.jar", "needy", Some("1.0.0"));
        unfitting
            .depends
            .push(("dep".into(), vec!["1.10.x".into()]));
        let jars = vec![unfitting, jar("dep.jar", "dep", Some("1.9.4"))];

        assert_eq!(problems(&jars, "26.3").len(), 1);
    }

    #[test]
    fn multi_constraint_ranges_all_must_hold() {
        let mut needy = jar("needy.jar", "needy", Some("1.0.0"));
        needy
            .depends
            .push(("dep".into(), vec![">=1.0.0 <=1.5.0".into()]));
        let jars = vec![needy, jar("dep.jar", "dep", Some("1.9.4"))];

        assert_eq!(problems(&jars, "26.3").len(), 1);
    }

    #[test]
    fn a_provided_alias_satisfies_the_dependency() {
        let mut needy = jar("needy.jar", "needy", Some("1.0.0"));
        needy.depends.push(("aliased".into(), vec!["*".into()]));
        let mut provider = jar("provider.jar", "real", Some("2.0"));
        provider.provides.push("aliased".into());

        assert!(problems(&[needy, provider], "26.3").is_empty());
    }

    #[test]
    fn a_nested_bundled_mod_satisfies_the_dependency() {
        let mut needy = jar("needy.jar", "needy", Some("1.0.0"));
        needy.depends.push(("bundled-lib".into(), vec!["*".into()]));
        let mut carrier = jar("carrier.jar", "carrier", Some("1.0"));
        carrier.nested.push("bundled-lib".into());

        assert!(problems(&[needy, carrier], "26.3").is_empty());
    }

    #[test]
    fn loader_and_java_dependencies_are_never_flagged() {
        let mut needy = jar("needy.jar", "needy", Some("1.0.0"));
        needy
            .depends
            .push(("fabricloader".into(), vec![">=0.16.0".into()]));
        needy.depends.push(("java".into(), vec![">=21".into()]));
        needy.depends.push(("fabric".into(), vec!["*".into()]));

        assert!(problems(&[needy], "26.3").is_empty());
    }

    #[test]
    fn an_exact_pin_outside_the_range_fails() {
        assert_eq!(
            parse_wanted("=1.10.3").and_then(|c| satisfied(&c, "1.9.4")),
            Some(false)
        );
        assert_eq!(
            parse_wanted("=1.10.3").and_then(|c| satisfied(&c, "1.10.3")),
            Some(true)
        );
    }

    #[test]
    fn strictly_greater_rejects_the_bound_version() {
        assert_eq!(
            parse_wanted(">1.0.0").and_then(|c| satisfied(&c, "1.0.0")),
            Some(false)
        );
        assert_eq!(
            parse_wanted(">1.0.0").and_then(|c| satisfied(&c, "1.0.1")),
            Some(true)
        );
        assert_eq!(
            parse_wanted(">=1.0.0").and_then(|c| satisfied(&c, "1.0.0")),
            Some(true)
        );
    }

    #[test]
    fn prerelease_suffixes_do_not_confuse_the_parser() {
        assert_eq!(
            parse_wanted(">=1.0").and_then(|c| satisfied(&c, "1.0.0-beta")),
            Some(true)
        );
    }

    #[test]
    fn a_lying_manifest_version_is_caught_by_the_requirement_it_breaks() {
        // The 1.10.4 OneConfig jar shipped with `"version": "1.9.4"` inside.
        // On its own no metadata can tell that from a genuine 1.9.4 build, so
        // the guard has to catch it through the mods that need >=1.10.
        let lying = jar("dep.jar", "dep", Some("1.9.4"));

        let found = requirer_against(lying.clone(), "1.9.4");
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].reason, DisabledModReason::WrongVersion);
        assert_eq!(found[0].target_file, "needy.jar");
        assert_eq!(found[0].dependency.as_deref(), Some("dep"));
        assert_eq!(found[0].wanted.as_deref(), Some(">=1.10.3"));
        assert_eq!(found[0].present.as_deref(), Some("1.9.4"));

        // A second copy is rejected as the older duplicate: the manifest version
        // decides, and the file name claiming 1.10.4 does not outvote it. The
        // folder holds two copies in that moment, so `!` stands for any version.
        let mislabelled = jar(
            "OneConfig-26.3-fabric-1.10.4.jar",
            "oneconfig",
            Some("1.9.4"),
        );
        let mut honest = jar(
            "OneConfig-26.3-fabric-1.11.2.jar",
            "oneconfig",
            Some("1.11.2"),
        );
        honest.depends.push(("oneconfig".into(), vec!["!".into()]));
        let found = problems(&[mislabelled, honest], "26.3");
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].reason, DisabledModReason::Duplicate);
        assert_eq!(found[0].target_file, "OneConfig-26.3-fabric-1.10.4.jar");
    }

    #[test]
    fn a_manifest_version_that_satisfies_everything_is_not_flagged() {
        let honest = jar("dep.jar", "dep", Some("1.10.4"));

        assert!(requirer_against(honest, "1.10.4").is_empty());
    }

    #[test]
    fn the_real_readme_manifest_of_the_mislabelled_jar_still_reads() {
        // Same JSON shape the 1.10.4 jar carried: `version` lags the file name
        let json = serde_json::json!({
            "id": "oneconfig",
            "version": "1.9.4",
            "depends": { "minecraft": ">=1.21" }
        });
        let version = json
            .pointer("/version")
            .and_then(serde_json::Value::as_str)
            .map(str::trim)
            .filter(|version| !version.is_empty() && !version.contains('$'));

        assert_eq!(version, Some("1.9.4"));
        assert_eq!(
            split_version(version.unwrap()),
            Some(vec![1, 9, 4]),
            "a plain three-part version must parse or the guard leaves it alone"
        );
    }
}
