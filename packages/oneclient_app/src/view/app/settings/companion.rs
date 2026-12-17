use freya::prelude::*;
use oneclient_core::game::companion::{CompanionState, InstallOutcome};

use super::{section_header, settings_page, settings_row};
use crate::components::{Button, IconType};
use crate::hooks::{use_active_cluster_id, use_dispatch};
use crate::i18n::{t, tf};
use crate::theme::{colors, text_size};

/// Optional companion mod: the launcher only touches the network once the
/// player presses the button, never on its own.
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
                rect()
                    .horizontal()
                    .spacing(8.)
                    .cross_align(Alignment::Center)
                    .child(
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
                                                || {
                                                    t("oneclient.settings.companion.installed")
                                                        .to_string()
                                                },
                                                |version| {
                                                    tf(
                                                        "oneclient.settings.companion.installed_version",
                                                        &[&version],
                                                    )
                                                },
                                            );
                                            dispatch
                                                .notify(t(
                                                    "oneclient.settings.companion.install_success",
                                                ))
                                                .body(body)
                                                .send();
                                        }
                                        Err(err) => {
                                            dispatch
                                                .notify(t(
                                                    "oneclient.settings.companion.install_failed",
                                                ))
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
                    ),
            ))
            .into_element()
    }
}

/// Reads the installed version, remembering why it could not be read so the row
/// can say "not installed" instead of showing a stale value.
async fn installed_version(cluster_id: Option<i64>) -> CompanionState {
    let Some(cluster_id) = cluster_id else {
        return CompanionState::NotInstalled;
    };
    let Ok(state) = crate::launcher::state() else {
        return CompanionState::NotInstalled;
    };
    let Ok(cluster) = state.clusters.get(cluster_id).await else {
        return CompanionState::NotInstalled;
    };

    oneclient_core::game::companion::state(&cluster).await
}

/// Installs the newest release and reports why it was refused. The game check
/// lives here and not only in the core so the player reads it as a normal
/// message rather than a download failure.
async fn install(cluster_id: Option<i64>) -> Result<InstallOutcome, String> {
    let Some(cluster_id) = cluster_id else {
        return Err(t("oneclient.settings.companion.no_cluster").to_string());
    };
    let state = crate::launcher::state().map_err(|err| err.to_string())?;
    let running = oneclient_core::game::is_running(&state, cluster_id);
    let cluster = state
        .clusters
        .get(cluster_id)
        .await
        .map_err(|err| err.to_string())?;

    oneclient_core::game::companion::install(&state.services, &cluster, running)
        .await
        .map_err(|err| err.to_string())
}
