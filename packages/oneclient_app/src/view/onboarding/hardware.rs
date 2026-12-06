use freya::prelude::*;
use freya::router::RouterContext;

use crate::components::{Button, Icon, IconType};
use crate::hooks::{
    query_error, query_is_loading, settled_or_loading, use_active_cluster_id, use_hardware,
};
use crate::i18n::{t, tf};
use crate::routes::Route;
use crate::theme::{colors, rounded, text_size};
use crate::ui::{border_all_color, note};
use crate::view::onboarding::{onboarding_page, step_heading, wizard_nav};

use oneclient_core::presets::{Hardware, Plan, Preset, plan, write_options};

#[derive(PartialEq)]
pub struct OnboardingHardware;

impl Component for OnboardingHardware {
    fn render(&self) -> impl IntoElement {
        let hardware_query = use_hardware();
        let hardware = settled_or_loading(&hardware_query);
        let failure = query_error(&hardware_query);
        let loaded = !query_is_loading(&hardware_query);
        let cluster_id = *use_active_cluster_id().read();

        let selected_plan = hardware.as_ref().map(|hardware| plan(hardware, None));
        let busy = use_state(|| false);
        let applied = use_state(|| false);
        let error = use_state(|| None::<String>);

        let apply = selected_plan.clone().map(|selected_plan| {
            let mut busy = busy;
            let mut applied = applied;
            let mut error = error;
            move |_: Event<PressEventData>| {
                if *busy.peek() {
                    return;
                }
                busy.set(true);
                error.set(None);
                let selected_plan = selected_plan.clone();
                spawn(async move {
                    match apply_preset(cluster_id, &selected_plan).await {
                        Ok(_) => applied.set(true),
                        Err(err) => error.set(Some(err)),
                    }
                    busy.set(false);
                });
            }
        });

        let error_text = error.read().clone().or(failure);
        let content = rect()
            .vertical()
            .width(Size::fill())
            .spacing(16.)
            .child(step_heading(
                t("oneclient.onboarding.hardware.title"),
                t("oneclient.onboarding.hardware.subtitle"),
            ))
            .maybe_child((!loaded && hardware.is_none()).then(|| detecting_card()))
            .maybe_child(selected_plan.as_ref().map(|selected_plan| {
                plan_card(selected_plan, *applied.read(), *busy.read(), apply)
            }))
            .maybe_child(applied.read().then(|| {
                note(
                    t("oneclient.onboarding.hardware.applied.body").to_string(),
                    colors::success(),
                )
            }))
            .maybe_child(
                error_text
                    .clone()
                    .map(|message| note(message, colors::danger())),
            )
            .maybe_child(Some(note(
                t("oneclient.onboarding.hardware.note").to_string(),
                colors::fg_secondary(),
            )))
            .into_element();

        let can_continue = !*busy.read();
        let next_label = if *busy.read() {
            t("oneclient.onboarding.hardware.applying")
        } else {
            t("oneclient.common.continue")
        };

        onboarding_page(
            hardware_card(hardware.as_ref(), selected_plan.as_ref()),
            content,
            wizard_nav(
                Some(Route::OnboardingSkin {}),
                Some(t("oneclient.onboarding.hardware.skip")),
                move |_| {
                    let _ = RouterContext::get().replace(Route::OnboardingSummary {});
                },
                next_label,
                can_continue,
                move |_| {
                    let _ = RouterContext::get().replace(Route::OnboardingSummary {});
                },
            ),
        )
    }
}

fn hardware_card(hardware: Option<&Hardware>, selected_plan: Option<&Plan>) -> Element {
    let body: Element = match hardware {
        Some(hardware) => rect()
            .vertical()
            .width(Size::fill())
            .spacing(16.)
            .child(
                rect()
                    .horizontal()
                    .width(Size::fill())
                    .spacing(14.)
                    .cross_align(Alignment::Center)
                    .child(
                        rect()
                            .width(Size::px(82.))
                            .height(Size::px(82.))
                            .center()
                            .corner_radius(rounded(18.))
                            .background(colors::brand().with_a(30))
                            .border(border_all_color(1., colors::brand().with_a(110)))
                            .child(
                                Icon::new(IconType::Settings04)
                                    .size(38.)
                                    .color(colors::brand()),
                            ),
                    )
                    .child(
                        rect()
                            .vertical()
                            .width(Size::flex(1.0))
                            .spacing(5.)
                            .child(
                                label()
                                    .text(t("oneclient.onboarding.hardware.detected"))
                                    .font_size(text_size(11.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .color(colors::fg_secondary()),
                            )
                            .child(
                                label()
                                    .text(gpu_label(hardware))
                                    .font_size(text_size(16.))
                                    .font_weight(FontWeight::SEMI_BOLD)
                                    .max_lines(2)
                                    .color(colors::fg_primary()),
                            ),
                    ),
            )
            .child(
                rect()
                    .vertical()
                    .width(Size::fill())
                    .spacing(1.)
                    .child(spec_row(
                        t("oneclient.onboarding.hardware.ram"),
                        tf(
                            "oneclient.onboarding.hardware.gb",
                            &[&(hardware.ram_mb / 1024).max(1)],
                        ),
                    ))
                    .child(spec_row(
                        t("oneclient.onboarding.hardware.refresh"),
                        tf("oneclient.onboarding.hardware.hz", &[&hardware.refresh_hz]),
                    )),
            )
            .maybe_child(selected_plan.map(|selected_plan| {
                rect()
                    .width(Size::fill())
                    .padding(Gaps::new(12., 14., 12., 14.))
                    .corner_radius(rounded(10.))
                    .background(colors::brand().with_a(22))
                    .border(border_all_color(1., colors::brand().with_a(80)))
                    .child(
                        label()
                            .text(preset_label(selected_plan.preset))
                            .font_size(text_size(13.))
                            .font_weight(FontWeight::SEMI_BOLD)
                            .color(colors::brand()),
                    )
                    .into_element()
            }))
            .into_element(),
        None => rect()
            .vertical()
            .width(Size::fill())
            .center()
            .spacing(10.)
            .child(
                Icon::new(IconType::Settings04)
                    .size(42.)
                    .color(colors::fg_secondary()),
            )
            .child(
                label()
                    .text(t("oneclient.settings.minecraft.hardware.detecting"))
                    .font_size(text_size(13.))
                    .color(colors::fg_secondary()),
            )
            .into_element(),
    };

    rect()
        .vertical()
        .width(Size::fill())
        .max_width(Size::px(390.))
        .spacing(22.)
        .padding(Gaps::new_all(26.))
        .corner_radius(rounded(20.))
        .background(colors::page_elevated())
        .border(border_all_color(1., colors::brand().with_a(80)))
        .child(
            rect()
                .horizontal()
                .width(Size::fill())
                .main_align(Alignment::SpaceBetween)
                .cross_align(Alignment::Center)
                .child(
                    label()
                        .text("RemixClient")
                        .font_size(text_size(18.))
                        .font_weight(FontWeight::BOLD)
                        .color(colors::brand()),
                )
                .child(
                    label()
                        .text(t("oneclient.onboarding.hardware.preset.badge"))
                        .font_size(text_size(10.))
                        .font_weight(FontWeight::MEDIUM)
                        .color(colors::fg_secondary()),
                ),
        )
        .child(body)
        .into_element()
}

fn detecting_card() -> Element {
    rect()
        .horizontal()
        .width(Size::fill())
        .cross_align(Alignment::Center)
        .spacing(10.)
        .padding(Gaps::new(16., 18., 16., 18.))
        .corner_radius(rounded(12.))
        .background(colors::page_elevated())
        .border(border_all_color(1., colors::component_border()))
        .child(
            Icon::new(IconType::Loading02)
                .size(16.)
                .color(colors::fg_secondary()),
        )
        .child(
            label()
                .text(t("oneclient.settings.minecraft.hardware.detecting"))
                .font_size(text_size(13.))
                .color(colors::fg_secondary()),
        )
        .into_element()
}

fn plan_card(
    selected_plan: &Plan,
    applied: bool,
    busy: bool,
    apply: Option<impl FnMut(Event<PressEventData>) + 'static>,
) -> Element {
    let apply = apply.expect("a plan is always shown with its apply callback");
    let fact = |name: &'static str, value: String| {
        rect()
            .vertical()
            .width(Size::percent(50.))
            .spacing(4.)
            .child(
                label()
                    .text(name)
                    .font_size(text_size(10.))
                    .font_weight(FontWeight::MEDIUM)
                    .color(colors::fg_secondary()),
            )
            .child(
                label()
                    .text(value)
                    .font_size(text_size(17.))
                    .font_weight(FontWeight::SEMI_BOLD)
                    .color(colors::fg_primary()),
            )
            .into_element()
    };

    let button = if applied {
        Button::new()
            .secondary()
            .width(Size::fill())
            .enabled(false)
            .child(Icon::new(IconType::Check).size(15.))
            .text(t("oneclient.settings.minecraft.hardware.applied"))
    } else {
        Button::new()
            .primary()
            .width(Size::fill())
            .enabled(!busy)
            .on_press(apply)
            .child(Icon::new(IconType::Rocket02).size(15.))
            .text(if busy {
                t("oneclient.onboarding.hardware.applying")
            } else {
                t("oneclient.onboarding.hardware.apply")
            })
    };

    rect()
        .vertical()
        .width(Size::fill())
        .spacing(14.)
        .padding(Gaps::new_all(18.))
        .corner_radius(rounded(14.))
        .background(colors::page_elevated())
        .border(border_all_color(1., colors::component_border()))
        .child(
            rect()
                .horizontal()
                .width(Size::fill())
                .main_align(Alignment::SpaceBetween)
                .cross_align(Alignment::Center)
                .child(
                    label()
                        .text(preset_label(selected_plan.preset))
                        .font_size(text_size(18.))
                        .font_weight(FontWeight::BOLD)
                        .color(colors::fg_primary()),
                )
                .child(
                    rect()
                        .horizontal()
                        .spacing(5.)
                        .cross_align(Alignment::Center)
                        .padding(Gaps::new_symmetric(4., 9.))
                        .corner_radius(rounded(999.))
                        .background(colors::brand().with_a(30))
                        .child(
                            label()
                                .text(t("oneclient.onboarding.hardware.recommended"))
                                .font_size(text_size(10.))
                                .font_weight(FontWeight::MEDIUM)
                                .color(colors::brand()),
                        ),
                ),
        )
        .child(
            rect()
                .vertical()
                .width(Size::fill())
                .spacing(10.)
                .child(
                    rect()
                        .horizontal()
                        .width(Size::fill())
                        .spacing(10.)
                        .child(fact(
                            t("oneclient.onboarding.hardware.fps"),
                            tf(
                                "oneclient.onboarding.hardware.fps_value",
                                &[&selected_plan.fps_cap],
                            ),
                        ))
                        .child(fact(
                            t("oneclient.onboarding.hardware.memory"),
                            tf(
                                "oneclient.onboarding.hardware.gb",
                                &[&(selected_plan.memory_mb / 1024).max(1)],
                            ),
                        )),
                )
                .child(
                    rect()
                        .horizontal()
                        .width(Size::fill())
                        .spacing(10.)
                        .child(fact(
                            t("oneclient.onboarding.hardware.render"),
                            tf(
                                "oneclient.onboarding.hardware.percent",
                                &[&selected_plan.render_scale_percent],
                            ),
                        ))
                        .child(fact(
                            t("oneclient.onboarding.hardware.view"),
                            tf(
                                "oneclient.onboarding.hardware.chunks",
                                &[&selected_plan.render_distance],
                            ),
                        )),
                ),
        )
        .child(button)
        .into_element()
}

fn spec_row(name: &'static str, value: String) -> Element {
    rect()
        .horizontal()
        .width(Size::fill())
        .main_align(Alignment::SpaceBetween)
        .cross_align(Alignment::Center)
        .padding(Gaps::new_symmetric(7., 0.))
        .child(
            label()
                .text(name)
                .font_size(text_size(12.))
                .color(colors::fg_secondary()),
        )
        .child(
            label()
                .text(value)
                .font_size(text_size(12.))
                .font_weight(FontWeight::MEDIUM)
                .color(colors::fg_primary()),
        )
        .into_element()
}

fn gpu_label(hardware: &Hardware) -> String {
    if hardware.gpu.trim().is_empty() {
        t("oneclient.onboarding.hardware.gpu_unknown").to_string()
    } else {
        hardware.gpu.clone()
    }
}

pub(super) fn preset_label(preset: Preset) -> &'static str {
    match preset {
        Preset::LowEnd => t("oneclient.onboarding.hardware.preset.low_end"),
        Preset::Balanced => t("oneclient.onboarding.hardware.preset.balanced"),
        Preset::Pvp => t("oneclient.onboarding.hardware.preset.pvp"),
    }
}

/// Writes the recommended plan into the selected cluster. Kept local to this
/// step because onboarding applies exactly one preset, with no overrides.
async fn apply_preset(cluster_id: Option<i64>, selected_plan: &Plan) -> Result<String, String> {
    let state = crate::launcher::state().map_err(|err| err.to_string())?;
    let cluster_id = cluster_id
        .ok_or_else(|| t("oneclient.settings.minecraft.hardware.no_cluster").to_string())?;
    if oneclient_core::game::is_running(&state, cluster_id) {
        return Err(t("oneclient.settings.minecraft.hardware.running").to_string());
    }

    let cluster = state
        .clusters
        .get(cluster_id)
        .await
        .map_err(|err| err.to_string())?;
    let dir = cluster.game_dir().map_err(|err| err.to_string())?;
    let path = dir.join("options.txt");

    write_options(&path, selected_plan).map_err(|err| err.to_string())?;
    Ok(path.display().to_string())
}
