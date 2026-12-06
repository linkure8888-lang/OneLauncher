use freya::prelude::*;
use freya::router::RouterContext;

use crate::components::{Button, Icon, IconType, ScrollArea};
use crate::hooks::{
    Actions, has_migration_data, use_dispatch, use_migration, use_onboarding_selection,
    use_settings_snapshot,
};
use crate::i18n::t;
use crate::routes::Route;
use crate::theme::{colors, rounded, text_size};
use crate::translations;
use crate::ui::border_all_color;
use crate::view::onboarding::{onboarding_page, step_heading, wizard_nav};

const LIST_MAX_H: f32 = 300.;

#[derive(PartialEq)]
pub struct OnboardingLanguage;

impl Component for OnboardingLanguage {
    fn render(&self) -> impl IntoElement {
        let current = use_settings_snapshot().settings.language;
        let dispatch = use_dispatch();
        let language = use_onboarding_selection().language;
        let migration_query = use_migration();
        let back = if has_migration_data(&migration_query) {
            Route::OnboardingMigration {}
        } else {
            Route::OnboardingTerms {}
        };

        let rows: Vec<Element> = translations::choices()
            .into_iter()
            .map(|code| {
                let active = code == current;
                language_row(code, active, dispatch.clone(), language)
            })
            .collect();

        let content = rect()
            .vertical()
            .width(Size::fill())
            .spacing(16.)
            .child(step_heading(
                t("oneclient.onboarding.language.title"),
                t("oneclient.onboarding.language.subtitle"),
            ))
            .child(
                label()
                    .text(t("oneclient.onboarding.language.choose"))
                    .font_size(text_size(15.))
                    .font_weight(FontWeight::MEDIUM)
                    .color(colors::fg_secondary()),
            )
            .child(
                ScrollArea::new()
                    .width(Size::fill())
                    .max_height(Size::px(LIST_MAX_H))
                    .show_scrollbar(true)
                    .spacing(4.)
                    .children(rows),
            )
            .into_element();

        onboarding_page(
            preview_card(),
            content,
            wizard_nav(
                Some(back),
                None,
                move |_| {},
                t("oneclient.common.next"),
                true,
                move |_| {
                    let _ = RouterContext::get().replace(Route::OnboardingSkin {});
                },
            ),
        )
    }
}

/// The mock launcher is drawn from the same keys as the real welcome screen, so
/// clicking a language changes this card in place before the user commits.
fn preview_card() -> impl IntoElement {
    rect()
        .vertical()
        .width(Size::fill())
        .max_width(Size::px(390.))
        .spacing(18.)
        .padding(Gaps::new_all(26.))
        .corner_radius(rounded(20.))
        .background(colors::page_elevated())
        .border(border_all_color(1., colors::brand().with_a(90)))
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
                    rect()
                        .horizontal()
                        .cross_align(Alignment::Center)
                        .spacing(6.)
                        .padding(Gaps::new_symmetric(5., 10.))
                        .corner_radius(rounded(999.))
                        .background(colors::brand().with_a(28))
                        .child(
                            rect()
                                .width(Size::px(6.))
                                .height(Size::px(6.))
                                .corner_radius(rounded(999.))
                                .background(colors::brand()),
                        )
                        .child(
                            label()
                                .text(t("oneclient.onboarding.language.preview.badge"))
                                .font_size(text_size(10.))
                                .font_weight(FontWeight::MEDIUM)
                                .color(colors::fg_secondary()),
                        ),
                ),
        )
        .child(
            rect()
                .vertical()
                .width(Size::fill())
                .spacing(8.)
                .padding(Gaps::new(18., 0., 4., 0.))
                .child(
                    label()
                        .text(t("oneclient.onboarding.welcome.title"))
                        .font_size(text_size(27.))
                        .font_weight(FontWeight::BOLD)
                        .max_lines(3)
                        .width(Size::fill())
                        .color(colors::fg_primary()),
                )
                .child(
                    label()
                        .text(t("oneclient.onboarding.welcome.subtitle"))
                        .font_size(text_size(14.))
                        .max_lines(3)
                        .width(Size::fill())
                        .color(colors::fg_secondary()),
                ),
        )
        .child(
            Button::new()
                .primary()
                .large()
                .width(Size::fill())
                .child(Icon::new(IconType::Play).size(16.))
                .text(t("oneclient.onboarding.language.preview.play")),
        )
        .child(
            rect()
                .horizontal()
                .width(Size::fill())
                .main_align(Alignment::Center)
                .spacing(8.)
                .child(
                    label()
                        .text("Minecraft 1.21.8")
                        .font_size(text_size(11.))
                        .color(colors::fg_secondary()),
                )
                .child(
                    label()
                        .text("·")
                        .font_size(text_size(11.))
                        .color(colors::fg_secondary()),
                )
                .child(
                    label()
                        .text("Fabric")
                        .font_size(text_size(11.))
                        .color(colors::fg_secondary()),
                ),
        )
        .into_element()
}

fn language_row(
    code: Option<String>,
    active: bool,
    dispatch: Actions,
    mut chosen: State<String>,
) -> Element {
    let (name, _) = translations::names(code.as_deref());

    let background = if active {
        colors::brand()
    } else {
        Color::TRANSPARENT
    };

    rect()
        .horizontal()
        .width(Size::fill())
        .content(Content::Flex)
        .cross_align(Alignment::Center)
        .padding(Gaps::new_symmetric(14., 20.))
        .corner_radius(rounded(10.))
        .background(background)
        .maybe(active, |el| {
            el.border(border_all_color(1., colors::brand()))
        })
        .a11y_role(AccessibilityRole::Button)
        .cursor(CursorIcon::Pointer)
        .on_press({
            let name = name.clone();
            move |_| {
                let code = code.clone();
                dispatch.edit_settings(|settings| settings.language = code);
                chosen.set(name.clone());
            }
        })
        .child(
            rect().width(Size::flex(1.0)).child(
                label()
                    .text(name)
                    .font_size(text_size(16.))
                    .font_weight(FontWeight::MEDIUM)
                    .color(colors::fg_primary()),
            ),
        )
        .into_element()
}
