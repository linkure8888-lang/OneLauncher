use freya::prelude::*;
use oneclient_core::{LibrarySkin, SkinModel};
use uuid::Uuid;

use freya::elements::image::ImageHandle;

use crate::components::{Button, Icon, IconType, ScrollArea};
use crate::hooks::{
    invalidate_skin_library, settled_or_loading, use_current_account, use_dispatch,
    use_skin_library,
};
use crate::i18n::t;
use crate::platform::open_url;
use crate::theme::{colors, rounded, text_size};
use crate::ui::border_all_color;

const CARD_WIDTH: f32 = 190.;

#[derive(PartialEq)]
pub struct Skins;

impl Component for Skins {
    fn render(&self) -> impl IntoElement {
        let library = use_skin_library();
        let skins = settled_or_loading(&library).unwrap_or_default();
        let account = settled_or_loading(&use_current_account()).flatten();
        let dispatch = use_dispatch();

        let add = {
            let dispatch = dispatch.clone();
            move |_: Event<PressEventData>| {
                let dispatch = dispatch.clone();
                spawn(async move {
                    let Some(file) = rfd::AsyncFileDialog::new()
                        .add_filter("PNG", &["png"])
                        .set_title(t("oneclient.skins.pick_file"))
                        .pick_file()
                        .await
                    else {
                        return;
                    };
                    let name = file
                        .file_name()
                        .trim_end_matches(".png")
                        .trim_end_matches(".PNG")
                        .to_string();
                    match oneclient_core::import_library_skin(
                        &name,
                        file.path().to_path_buf(),
                        None,
                        SkinModel::Classic,
                    )
                    .await
                    {
                        Ok(_) => {
                            invalidate_skin_library().await;
                            dispatch.notify(t("oneclient.skins.imported")).send();
                        }
                        Err(err) => {
                            dispatch
                                .notify(t("oneclient.skins.import_failed"))
                                .body(err)
                                .error()
                                .send();
                        }
                    }
                });
            }
        };

        let body: Element = if skins.is_empty() {
            // The add tile must be here too: on a clean install this is the only
            // way to import the first skin.
            rect()
                .vertical()
                .width(Size::fill())
                .spacing(16.)
                .child(
                    rect()
                        .horizontal()
                        .width(Size::fill())
                        .content(Content::wrap_spacing(16.))
                        .child(add_tile(add.clone())),
                )
                .child(empty_state())
                .into_element()
        } else {
            let mut grid = rect()
                .horizontal()
                .width(Size::fill())
                .content(Content::wrap_spacing(16.))
                .child(add_tile(add.clone()));
            for (id, skin) in skins {
                grid = grid.child(SkinCard {
                    id,
                    skin,
                    account_id: account.as_ref().map(|account| account.id),
                    account_offline: account.as_ref().is_some_and(|account| account.is_offline()),
                });
            }
            grid.into_element()
        };

        // torin double-counts horizontal padding on a width-fill child inside
        // a ScrollArea: the page then overflows the window edge by the padding
        // amount. The padding belongs on the wrapper outside the scroll area,
        // like the other pages do.
        rect()
            .vertical()
            .width(Size::fill())
            .height(Size::fill())
            .overflow(Overflow::Clip)
            .padding(Gaps::new(0., 40., 40., 40.))
            .child(
                ScrollArea::new()
                    .width(Size::fill())
                    .height(Size::fill())
                    .child(
                        rect()
                            .vertical()
                            .width(Size::fill())
                            .spacing(24.)
                            .child(
                                rect()
                                    .horizontal()
                                    .width(Size::fill())
                                    .cross_align(Alignment::Center)
                                    .spacing(16.)
                                    .child(
                                        rect()
                                            .vertical()
                                            .width(Size::flex(1.0))
                                            .spacing(2.)
                                            .child(
                                                label()
                                                    .text(t("oneclient.skins.title"))
                                                    .font_size(text_size(32.))
                                                    .font_weight(FontWeight::BOLD)
                                                    .color(colors::fg_primary()),
                                            )
                                            .child(
                                                label()
                                                    .text(t("oneclient.skins.subtitle"))
                                                    .font_size(text_size(13.))
                                                    .color(colors::fg_secondary()),
                                            ),
                                    ),
                            )
                            .child(
                                rect()
                                    .vertical()
                                    .width(Size::fill())
                                    .spacing(12.)
                                    .child(section_header(t("oneclient.skins.section").to_string()))
                                    .child(body),
                            )
                            .child(cosmetics_section()),
                    ),
            )
    }
}

fn section_header(title: String) -> Element {
    label()
        .text(title)
        .font_size(text_size(16.))
        .font_weight(FontWeight::BOLD)
        .color(colors::fg_primary())
        .into_element()
}

/// Placeholder row for the future cosmetics section: what is coming and how to support the
/// project while it is not there yet.
fn cosmetics_section() -> Element {
    let support = move |_: Event<PressEventData>| {
        open_url("https://t.me/remixclient_ru");
    };

    let item_chip = |icon: IconType, label_text: &'static str| {
        rect()
            .horizontal()
            .spacing(6.)
            .padding(Gaps::new_all(8.))
            .cross_align(Alignment::Center)
            .corner_radius(rounded(8.))
            .background(colors::component_bg())
            .border(border_all_color(1., colors::component_border()))
            .child(Icon::new(icon).size(16.).color(colors::fg_secondary()))
            .child(
                label()
                    .text(label_text)
                    .font_size(text_size(12.))
                    .color(colors::fg_secondary()),
            )
    };

    rect()
        .vertical()
        .width(Size::fill())
        .spacing(12.)
        .child(section_header(
            t("oneclient.appearance.cosmetics_section").to_string(),
        ))
        .child(
            rect()
                .horizontal()
                .width(Size::fill())
                // torin's wrap_spacing only kicks in when a child wraps to the next
                // line; siblings on one line are spaced by the regular spacing.
                .spacing(24.)
                .content(Content::wrap_spacing(24.))
                .child(
                    rect()
                        .vertical()
                        .width(Size::px(CARD_WIDTH * 2.))
                        .spacing(10.)
                        .padding(Gaps::new_all(16.))
                        .corner_radius(rounded(12.))
                        .background(colors::page_elevated())
                        .border(border_all_color(1., colors::component_border()))
                        .child(
                            rect()
                                .horizontal()
                                .spacing(8.)
                                .cross_align(Alignment::Center)
                                .child(
                                    Icon::new(IconType::PaintPour)
                                        .size(20.)
                                        .color(colors::brand()),
                                )
                                .child(
                                    label()
                                        .text(t("oneclient.cosmetics.soon.title"))
                                        .font_size(text_size(14.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .color(colors::fg_primary()),
                                )
                                // The currency badge lives in the title row: it never
                                // wraps into a cramped second line of chips.
                                .child(
                                    rect()
                                        .horizontal()
                                        .spacing(6.)
                                        .padding(Gaps::new_symmetric(6., 10.))
                                        .cross_align(Alignment::Center)
                                        .corner_radius(rounded(8.))
                                        .background(colors::component_bg())
                                        .child(
                                            Icon::new(IconType::Coin)
                                                .size(14.)
                                                .color(colors::brand()),
                                        )
                                        .child(
                                            label()
                                                .text(t("oneclient.cosmetics.coin"))
                                                .font_size(text_size(11.))
                                                .font_weight(FontWeight::MEDIUM)
                                                .color(colors::brand()),
                                        ),
                                ),
                        )
                        .child(
                            label()
                                .text(t("oneclient.cosmetics.soon.body"))
                                .font_size(text_size(12.))
                                .color(colors::fg_secondary()),
                        )
                        .child(
                            rect()
                                .horizontal()
                                .spacing(10.)
                                .child(item_chip(
                                    IconType::Cape,
                                    t("oneclient.cosmetics.item.cape"),
                                ))
                                .child(item_chip(
                                    IconType::Wings,
                                    t("oneclient.cosmetics.item.wings"),
                                ))
                                .child(item_chip(IconType::Hat, t("oneclient.cosmetics.item.hat"))),
                        ),
                )
                .child(
                    rect()
                        .vertical()
                        .width(Size::px(CARD_WIDTH * 2.))
                        .spacing(8.)
                        .padding(Gaps::new_all(16.))
                        .corner_radius(rounded(12.))
                        .background(colors::page_elevated())
                        .border(border_all_color(1., colors::component_border()))
                        .child(Icon::new(IconType::Send01).size(24.).color(colors::brand()))
                        .child(
                            label()
                                .text(t("oneclient.cosmetics.support.title"))
                                .font_size(text_size(14.))
                                .font_weight(FontWeight::MEDIUM)
                                .color(colors::fg_primary()),
                        )
                        .child(
                            label()
                                .text(t("oneclient.cosmetics.support.body"))
                                .font_size(text_size(12.))
                                .color(colors::fg_secondary()),
                        )
                        .child(
                            Button::new()
                                .primary()
                                .small()
                                .on_press(support)
                                .text(t("oneclient.cosmetics.support.open")),
                        ),
                ),
        )
        .into_element()
}

fn empty_state() -> Element {
    rect()
        .vertical()
        .width(Size::fill())
        .padding(Gaps::new_all(40.))
        .center()
        .spacing(10.)
        .corner_radius(rounded(14.))
        .background(colors::page_elevated())
        .border(border_all_color(1., colors::component_border()))
        .child(
            Icon::new(IconType::Brush01)
                .size(28.)
                .color(colors::fg_secondary()),
        )
        .child(
            label()
                .text(t("oneclient.skins.empty.title"))
                .font_size(text_size(15.))
                .font_weight(FontWeight::MEDIUM)
                .color(colors::fg_primary()),
        )
        .child(
            label()
                .text(t("oneclient.skins.empty.body"))
                .font_size(text_size(12.))
                .text_align(TextAlign::Center)
                .color(colors::fg_secondary()),
        )
        .into_element()
}

#[derive(PartialEq)]
struct SkinCard {
    id: Uuid,
    skin: LibrarySkin,
    account_id: Option<Uuid>,
    account_offline: bool,
}

impl Component for SkinCard {
    fn render(&self) -> impl IntoElement {
        let dispatch = use_dispatch();
        let id = self.id;
        let account_id = self.account_id;
        let can_apply = account_id.is_some() && self.account_offline;

        let apply = {
            let dispatch = dispatch.clone();
            move |_: Event<PressEventData>| {
                let Some(account_id) = account_id else {
                    return;
                };
                let dispatch = dispatch.clone();
                spawn(async move {
                    match oneclient_core::apply_library_skin(account_id, id).await {
                        Ok(_) => {
                            dispatch.notify(t("oneclient.skins.applied")).send();
                        }
                        Err(err) => {
                            dispatch
                                .notify(t("oneclient.skins.apply_failed"))
                                .body(err)
                                .error()
                                .send();
                        }
                    }
                });
            }
        };

        let remove = {
            let dispatch = dispatch.clone();
            move |_: Event<PressEventData>| {
                let dispatch = dispatch.clone();
                spawn(async move {
                    if let Err(err) = oneclient_core::delete_library_skin(id).await {
                        dispatch
                            .notify(t("oneclient.skins.delete_failed"))
                            .body(err)
                            .error()
                            .send();
                        return;
                    }
                    invalidate_skin_library().await;
                });
            }
        };

        let preview = oneclient_core::library_head_path(id).ok();

        rect()
            .vertical()
            .width(Size::px(CARD_WIDTH))
            .spacing(10.)
            .padding(Gaps::new_all(12.))
            .corner_radius(rounded(12.))
            .background(colors::page_elevated())
            .border(border_all_color(1., colors::component_border()))
            .child(
                rect()
                    .width(Size::fill())
                    .height(Size::px(CARD_WIDTH - 24.))
                    .corner_radius(rounded(8.))
                    .overflow(Overflow::Clip)
                    .background(colors::component_bg())
                    .maybe_child(preview.map(|path| SkinHead { path })),
            )
            .child(
                label()
                    .text(self.skin.name.clone())
                    .font_size(text_size(13.))
                    .font_weight(FontWeight::MEDIUM)
                    .max_lines(1)
                    .color(colors::fg_primary()),
            )
            .child(
                label()
                    .text(match self.skin.model {
                        SkinModel::Classic => t("oneclient.skins.model.classic"),
                        SkinModel::Slim => t("oneclient.skins.model.slim"),
                    })
                    .font_size(text_size(11.))
                    .color(colors::fg_secondary()),
            )
            .child(
                rect()
                    .horizontal()
                    .width(Size::fill())
                    .spacing(6.)
                    .child(
                        Button::new()
                            .primary()
                            .small()
                            .enabled(can_apply)
                            .on_press(apply)
                            .text(t("oneclient.skins.apply")),
                    )
                    .child(
                        Button::new()
                            .ghost()
                            .small()
                            .on_press(remove)
                            .child(Icon::new(IconType::Trash01).size(13.)),
                    ),
            )
    }
}

fn add_tile(on_press: impl FnMut(Event<PressEventData>) + 'static) -> Element {
    rect()
        .vertical()
        .width(Size::px(CARD_WIDTH))
        .spacing(8.)
        .padding(Gaps::new_all(12.))
        .corner_radius(rounded(12.))
        .background(colors::component_bg())
        .border(border_all_color(1., colors::component_border()))
        .center()
        .cursor(CursorIcon::Pointer)
        .on_press(on_press)
        .child(Icon::new(IconType::Plus).size(26.).color(colors::brand()))
        .child(
            label()
                .text(t("oneclient.skins.add"))
                .font_size(text_size(13.))
                .font_weight(FontWeight::MEDIUM)
                .color(colors::fg_primary()),
        )
        .into_element()
}

/// Loads a PNG head preview straight from disk.
///
/// `LocalImage` keeps coming back empty for library files (its query stays
/// pending), so the preview is decoded here once on mount instead.
#[derive(PartialEq)]
struct SkinHead {
    path: std::path::PathBuf,
}

impl Component for SkinHead {
    fn render(&self) -> impl IntoElement {
        let mut handle = use_state(|| None::<ImageHandle>);
        if handle.read().is_none() {
            let path = self.path.clone();
            use_hook(move || {
                spawn(async move {
                    if let Ok(raw) = tokio::fs::read(&path).await {
                        let bytes = bytes::Bytes::from(raw);
                        if let Some(image) = crate::components::decode_local_image(&bytes) {
                            handle.set(Some(image));
                        }
                    }
                });
            });
        }

        rect()
            .width(Size::fill())
            .height(Size::fill())
            .center()
            .maybe_child(handle.read().clone().map(|image| {
                freya::prelude::image(image)
                    .width(Size::fill())
                    .height(Size::fill())
                    .aspect_ratio(AspectRatio::Min)
                    .image_cover(ImageCover::Center)
            }))
    }
}
