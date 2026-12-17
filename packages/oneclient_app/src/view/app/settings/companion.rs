use freya::prelude::*;
use oneclient_core::game::companion::{CompanionState, InstallOutcome};

use super::{section_header, settings_page, settings_row};
use crate::components::{Button, IconType, toggle_controlled};
use crate::hooks::{use_active_cluster_id, use_dispatch};
use crate::i18n::{t, tf};
use crate::theme::{colors, text_size};

/// Optional companion mod: the launcher only touches the network once the
/// player presses the button, never on its own.
///
/// A page of its own rather than a row inside Settings → Minecraft: that page
/// is long, and this one fits on a single screen without scrolling.
#[derive(PartialEq)]
pub struct SettingsCompanion;

impl Component for SettingsCompanion {
    fn render(&self) -> impl IntoElement {
        let dispatch = use_dispatch();
        let cluster_id = use_active_cluster_id();
        let status = use_state(|| None::<CompanionState>);
        let mut busy = use_state(|| false);

        // The mods folder can change between launches and reinstalls, so the
        // version shown is re-read whenever the page is built rather than cached
        let initial_status = status;
        use_hook(|| {
            let cluster_id = *cluster_id.read();
            let status = initial_status;
            spawn(async move {
                let mut status = status;
                status.set(Some(installed_version(cluster_id).await));
            });
        });

        let current = status.read().clone();
        let installed = matches!(current, Some(CompanionState::Installed { .. }));
        let title = if installed {
            t("oneclient.settings.companion.installed_title")
        } else {
            t("oneclient.settings.companion.title")
        };
        let description = match &current {
            Some(CompanionState::Installed { version }) => version.clone().map_or_else(
                || t("oneclient.settings.companion.installed").to_string(),
                |version| {
                    tf(
                        "oneclient.settings.companion.installed_version",
                        &[&version],
                    )
                },
            ),
            Some(CompanionState::NotInstalled) => {
                t("oneclient.settings.companion.not_installed").to_string()
            }
            None => t("oneclient.settings.companion.description").to_string(),
        };

        let install_dispatch = dispatch.clone();
        let installing = *busy.read();
        let button_label = if installed {
            t("oneclient.settings.companion.update")
        } else {
            t("oneclient.settings.companion.install")
        };

        settings_page()
            .child(section_header(t("oneclient.settings.companion.section")))
            .child(settings_row(
                IconType::Rocket02,
                title,
                description,
                Button::new()
                    .primary()
                    .small()
                    .enabled(!installing)
                    .on_press(move |_| {
                        if *busy.read() {
                            return;
                        }
                        busy.set(true);
                        let dispatch = install_dispatch.clone();
                        let mut busy = busy;
                        let mut status = status;
                        let cluster_id = *cluster_id.read();
                        spawn(async move {
                            let outcome = install(cluster_id).await;
                            busy.set(false);
                            match outcome {
                                Ok(InstallOutcome::AlreadyCurrent { .. }) => {
                                    dispatch
                                        .notify(t("oneclient.settings.companion.up_to_date"))
                                        .send();
                                }
                                Ok(InstallOutcome::Installed { version }) => {
                                    let body = version.map_or_else(
                                        || t("oneclient.settings.companion.installed").to_string(),
                                        |version| {
                                            tf(
                                                "oneclient.settings.companion.installed_version",
                                                &[&version],
                                            )
                                        },
                                    );
                                    dispatch
                                        .notify(t("oneclient.settings.companion.install_success"))
                                        .body(body)
                                        .send();
                                }
                                Err(err) => {
                                    dispatch
                                        .notify(t("oneclient.settings.companion.install_failed"))
                                        .body(err)
                                        .error()
                                        .send();
                                }
                            }
                            status.set(Some(installed_version(cluster_id).await));
                        });
                    })
                    .child(
                        label()
                            .text(button_label)
                            .font_size(text_size(13.))
                            .color(colors::fg_primary()),
                    ),
            ))
            .child(section_header(t(
                "oneclient.settings.companion.effects_section",
            )))
            .child(effects_row(*cluster_id.read()))
            .child(
                label()
                    .text(t("oneclient.settings.companion.effects_hint"))
                    .font_size(text_size(11.5))
                    .color(colors::fg_secondary()),
            )
            .into_element()
    }
}

/// One switch per render effect, stored in the mod's config so the game and the
/// launcher always read the same value.
fn effects_row(cluster_id: Option<i64>) -> impl IntoElement {
    let effects = use_state(|| None::<oneclient_core::game::companion::Effects>);

    let initial = effects;
    use_hook(move || {
        let effects = initial;
        spawn(async move {
            let mut effects = effects;
            effects.set(Some(load_effects(cluster_id).await));
        });
    });

    let current = effects.read().unwrap_or_default();
    let clear_water = current.clear_water;

    settings_row(
        IconType::Sliders04,
        t("oneclient.settings.companion.clear_water"),
        t("oneclient.settings.companion.clear_water_description"),
        toggle_controlled(
            clear_water,
            EventHandler::from(move |_: ()| {
                let mut effects = effects;
                spawn(async move {
                    let mut next = effects.read().unwrap_or_default();
                    next.clear_water = !next.clear_water;
                    // Optimistic: the row flips at once, and a failed write puts it back
                    effects.set(Some(next));
                    if save_effects(cluster_id, next).await.is_err() {
                        effects.set(None);
                    }
                });
            }),
        ),
    )
}

async fn load_effects(cluster_id: Option<i64>) -> oneclient_core::game::companion::Effects {
    let Ok(state) = crate::launcher::state() else {
        return Default::default();
    };
    let Some(cluster) = resolve_cluster(&state, cluster_id).await else {
        return Default::default();
    };

    oneclient_core::game::companion::effects(&cluster).await
}

async fn save_effects(
    cluster_id: Option<i64>,
    effects: oneclient_core::game::companion::Effects,
) -> Result<(), String> {
    let state = crate::launcher::state().map_err(|err| err.to_string())?;
    let cluster = resolve_cluster(&state, cluster_id)
        .await
        .ok_or_else(|| t("oneclient.settings.companion.no_cluster").to_string())?;

    oneclient_core::game::companion::set_effects(&cluster, effects)
        .await
        .map_err(|err| err.to_string())
}

/// Reads the installed version, remembering why it could not be read so the row
/// can say "not installed" instead of showing a stale value.
///
/// Settings pages have no cluster of their own: the active id stays empty until
/// the player picks an instance on Home. Falling back to the most recently
/// played one keeps the page honest instead of claiming "not installed" while
/// the jar sits in the instance the player actually uses.
async fn installed_version(cluster_id: Option<i64>) -> CompanionState {
    let Ok(state) = crate::launcher::state() else {
        return CompanionState::NotInstalled;
    };
    let Some(cluster) = resolve_cluster(&state, cluster_id).await else {
        return CompanionState::NotInstalled;
    };

    oneclient_core::game::companion::state(&cluster).await
}

/// The instance this page acts on: the active one when there is one, otherwise
/// the most recently played, which is the same choice Home makes.
async fn resolve_cluster(
    state: &std::sync::Arc<oneclient_core::LauncherState>,
    cluster_id: Option<i64>,
) -> Option<oneclient_core::Cluster> {
    if let Some(cluster_id) = cluster_id
        && let Ok(cluster) = state.clusters.get(cluster_id).await
    {
        return Some(cluster);
    }

    let clusters = state.clusters.list().await.ok()?;
    clusters
        .into_iter()
        .max_by_key(|cluster| (cluster.last_played, cluster.id))
}

/// Installs the newest release and reports why it was refused. The game check
/// lives here and not only in the core so the player reads it as a normal
/// message rather than a download failure.
async fn install(cluster_id: Option<i64>) -> Result<InstallOutcome, String> {
    let state = crate::launcher::state().map_err(|err| err.to_string())?;
    let cluster = resolve_cluster(&state, cluster_id)
        .await
        .ok_or_else(|| t("oneclient.settings.companion.no_cluster").to_string())?;
    let running = oneclient_core::game::is_running(&state, cluster.id);

    oneclient_core::game::companion::install(&state.services, &cluster, running)
        .await
        .map_err(|err| err.to_string())
}
