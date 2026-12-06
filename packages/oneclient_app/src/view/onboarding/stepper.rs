use freya::prelude::*;
use freya::router::RouterContext;

use crate::Route;
use crate::components::{Button, Icon, IconType};
use crate::hooks::use_dispatch;
use crate::i18n::t;
use crate::theme::{colors, rounded, text_size};
use crate::ui::border_all_color;

use super::WIZARD_STEPS;

/// Numbered rail shared by every wizard page. The skip button is the escape
/// hatch that keeps a fresh install from being trapped in onboarding.
pub(crate) fn onboarding_stepper(active: usize) -> impl IntoElement {
    let dispatch = use_dispatch();
    let mut nodes: Vec<Element> = Vec::new();

    for index in 0..WIZARD_STEPS {
        if index > 0 {
            nodes.push(
                rect()
                    .width(Size::px(22.))
                    .height(Size::px(1.))
                    .background(if index <= active {
                        colors::brand().with_a(120)
                    } else {
                        colors::component_border()
                    })
                    .into_element(),
            );
        }

        // Literal calls keep every rail label discoverable by the i18n test.
        let step_label = match index {
            0 => t("oneclient.onboarding.steps.language"),
            1 => t("oneclient.onboarding.steps.skin"),
            2 => t("oneclient.onboarding.steps.hardware"),
            _ => t("oneclient.onboarding.steps.ready"),
        };
        let done = index < active;
        let current = index == active;
        let accent = if done || current {
            colors::brand()
        } else {
            colors::component_border()
        };
        let background = if done {
            colors::brand()
        } else if current {
            colors::brand().with_a(26)
        } else {
            Color::TRANSPARENT
        };

        let number: Element = if done {
            Icon::new(IconType::Check).size(12.).into_element()
        } else {
            label()
                .text((index + 1).to_string())
                .font_size(text_size(11.))
                .font_weight(FontWeight::BOLD)
                .color(if current {
                    colors::fg_primary()
                } else {
                    colors::fg_secondary()
                })
                .into_element()
        };

        nodes.push(
            rect()
                .horizontal()
                .spacing(7.)
                .cross_align(Alignment::Center)
                .child(
                    rect()
                        .width(Size::px(24.))
                        .height(Size::px(24.))
                        .center()
                        .corner_radius(rounded(999.))
                        .background(background)
                        .border(border_all_color(1.5, accent))
                        .child(number),
                )
                .child(
                    label()
                        .text(step_label)
                        .font_size(text_size(12.))
                        .font_weight(if current {
                            FontWeight::SEMI_BOLD
                        } else {
                            FontWeight::MEDIUM
                        })
                        .color(if done || current {
                            colors::fg_primary()
                        } else {
                            colors::fg_secondary()
                        }),
                )
                .into_element(),
        );
    }

    let skip = Button::new()
        .ghost()
        .small()
        .on_press(move |_| {
            // seen_onboarding is the persisted "wizard done" flag startup reads.
            dispatch.mark_onboarding_seen();
            let _ = RouterContext::get().replace(Route::Home {});
        })
        .text(t("oneclient.onboarding.skip"));

    rect()
        .horizontal()
        .width(Size::fill())
        .cross_align(Alignment::Center)
        .spacing(12.)
        .padding(Gaps::new(10., 40., 4., 40.))
        .child(rect().width(Size::px(116.)))
        .child(
            rect()
                .horizontal()
                .width(Size::flex(1.0))
                .main_align(Alignment::Center)
                .cross_align(Alignment::Center)
                .spacing(10.)
                .children(nodes),
        )
        .child(
            rect()
                .width(Size::px(116.))
                .main_align(Alignment::End)
                .child(skip),
        )
        .into_element()
}
