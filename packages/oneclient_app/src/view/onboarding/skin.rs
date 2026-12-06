use bytes::Bytes;
use freya::elements::image::ImageHandle;
use freya::prelude::*;
use freya::query::{MutationCapability, MutationStateData, UseMutation};
use freya::router::RouterContext;
use oneclient_auth::{MinecraftAccount, offline_uuid, validate_offline_username};
use oneclient_core::{LibrarySkin, SkinModel, apply_library_skin, library_skin_path};
use uuid::Uuid;

use crate::AppAssets;
use crate::components::{Avatar, Icon, IconType, PlayerModel, ScrollArea, TextInput};
use crate::hooks::{
    AddOfflineAccountKeys, mutation_is_running, mutation_ok, query_is_loading, settled_or_loading,
    try_default_account, use_add_offline_account, use_current_account, use_skin_library,
};
use crate::i18n::{t, tf};
use crate::routes::Route;
use crate::theme::{colors, rounded, text_size};
use crate::ui::{border_all_color, note};
use crate::view::onboarding::{onboarding_page, step_heading, wizard_nav};

#[derive(PartialEq)]
pub struct OnboardingSkin;

impl Component for OnboardingSkin {
    fn render(&self) -> impl IntoElement {
        let library_query = use_skin_library();
        let library = settled_or_loading(&library_query).unwrap_or_default();
        let account_query = use_current_account();
        let add_offline = use_add_offline_account();

        let account = try_default_account(&account_query).or_else(|| mutation_ok(&add_offline));
        let account_loaded = !query_is_loading(&account_query);
        let username = use_state(|| {
            account
                .as_ref()
                .map(|account| account.username.clone())
                .unwrap_or_default()
        });
        let selected = use_state(|| None::<Uuid>);
        let error = use_state(|| None::<String>);
        let applying = use_state(|| false);

        let name = username.read().trim().to_string();
        let has_account = account.is_some();
        let pending = mutation_is_running(&add_offline) || *applying.read();
        let valid = has_account || validate_offline_username(&name).is_ok();
        let mutation_error = mutation_err_text(&add_offline);
        let shown_error = error.read().clone().or(mutation_error);

        let add = add_offline.clone();
        let mut on_next = {
            let account = account.clone();
            let mut error = error;
            let mut applying = applying;
            let selected = selected;
            move |_| {
                if *applying.peek() || mutation_is_running(&add) {
                    return;
                }
                error.set(None);

                let Some(account) = account.clone() else {
                    let name = username.peek().trim().to_string();
                    add.mutate(AddOfflineAccountKeys { username: name });
                    return;
                };

                let Some(skin_id) = *selected.read() else {
                    let _ = RouterContext::get().replace(Route::OnboardingHardware {});
                    return;
                };

                applying.set(true);
                let mut applying = applying;
                let mut error = error;
                spawn(async move {
                    match apply_library_skin(account.id, skin_id).await {
                        Ok(_) => {
                            let _ = RouterContext::get().replace(Route::OnboardingHardware {});
                        }
                        Err(err) => {
                            error.set(Some(tf("oneclient.onboarding.skin.apply_failed", &[&err])));
                            applying.set(false);
                        }
                    }
                });
            }
        };

        // A fresh offline account is created before the skin is copied onto it.
        // The mutation result is the only reliable account id on this frame.
        let created = mutation_ok(&add_offline).map(|account| account.id);
        use_side_effect_with_deps(&created, move |created| {
            let Some(account_id) = *created else {
                return;
            };
            let skin_id = *selected.peek();
            let mut applying = applying;
            let mut error = error;
            applying.set(true);
            spawn(async move {
                if let Some(skin_id) = skin_id
                    && let Err(err) = apply_library_skin(account_id, skin_id).await
                {
                    error.set(Some(tf("oneclient.onboarding.skin.apply_failed", &[&err])));
                    applying.set(false);
                    return;
                }
                let _ = RouterContext::get().replace(Route::OnboardingHardware {});
            });
        });

        let account_block: Element = match &account {
            Some(account) => account_preview(account),
            None => nickname_form(username, &name, valid, has_account),
        };

        let library_block: Element = if library.is_empty() {
            empty_library()
        } else {
            let rows: Vec<Element> = library
                .iter()
                .map(|(id, skin)| skin_row(*id, skin, *selected.read() == Some(*id), selected))
                .collect();
            ScrollArea::new()
                .width(Size::fill())
                .max_height(Size::px(176.))
                .show_scrollbar(true)
                .spacing(4.)
                .children(rows)
                .into_element()
        };

        let content = rect()
            .vertical()
            .width(Size::fill())
            .spacing(16.)
            .child(step_heading(
                t("oneclient.onboarding.skin.title"),
                t("oneclient.onboarding.skin.subtitle"),
            ))
            .child(account_block)
            .child(
                label()
                    .text(t("oneclient.onboarding.skin.library"))
                    .font_size(text_size(15.))
                    .font_weight(FontWeight::MEDIUM)
                    .color(colors::fg_secondary()),
            )
            .child(library_block)
            .maybe_child(shown_error.map(|message| note(message, colors::danger())))
            .into_element();

        let can_continue = valid && !pending && account_loaded;
        let label = if *applying.read() {
            t("oneclient.onboarding.skin.applying")
        } else if mutation_is_running(&add_offline) {
            t("oneclient.onboarding.skin.creating")
        } else {
            t("oneclient.common.continue")
        };

        onboarding_page(
            preview_card(
                selected.read().and_then(|id| {
                    library
                        .iter()
                        .find(|(skin_id, _)| *skin_id == id)
                        .map(|(id, skin)| (*id, skin.clone()))
                }),
                account.clone(),
                name,
            ),
            content,
            wizard_nav(
                Some(Route::OnboardingLanguage {}),
                Some(t("oneclient.onboarding.skin.later")),
                move |_| {
                    let _ = RouterContext::get().replace(Route::OnboardingHardware {});
                },
                label,
                can_continue,
                move |_| on_next(()),
            ),
        )
    }
}

fn preview_card(
    chosen: Option<(Uuid, LibrarySkin)>,
    account: Option<MinecraftAccount>,
    username: String,
) -> impl IntoElement {
    let (library_id, slim) = match &chosen {
        Some((id, skin)) => (Some(*id), skin.model == SkinModel::Slim),
        None => (None, false),
    };
    let account_id = account
        .as_ref()
        .filter(|account| account.is_offline())
        .map(|account| account.id);
    let display_name = account
        .as_ref()
        .map(|account| account.username.clone())
        .filter(|name| !name.is_empty())
        .unwrap_or(username);

    rect()
        .vertical()
        .width(Size::fill())
        .max_width(Size::px(390.))
        .height(Size::px(380.))
        .content(Content::Flex)
        .corner_radius(rounded(20.))
        .background(colors::page_elevated())
        .border(border_all_color(1., colors::brand().with_a(80)))
        .overflow(Overflow::Clip)
        .child(
            rect()
                .width(Size::fill())
                .height(Size::flex(1.0))
                .child(SkinPreview {
                    library_id,
                    slim,
                    username: display_name,
                    account_id,
                }),
        )
        .child(
            rect()
                .horizontal()
                .width(Size::fill())
                .center()
                .spacing(8.)
                .padding(Gaps::new_symmetric(10., 14.))
                .background(colors::page())
                .border(border_all_color(1., colors::component_border()))
                .child(
                    Icon::new(IconType::RefreshCw01)
                        .size(13.)
                        .color(colors::fg_secondary()),
                )
                .child(
                    label()
                        .text(t("oneclient.onboarding.skin.drag"))
                        .font_size(text_size(11.))
                        .color(colors::fg_secondary()),
                ),
        )
        .into_element()
}

#[derive(PartialEq)]
struct SkinPreview {
    library_id: Option<Uuid>,
    slim: bool,
    username: String,
    account_id: Option<Uuid>,
}

impl Component for SkinPreview {
    fn render(&self) -> impl IntoElement {
        let mut bytes = use_state(|| None::<Bytes>);
        use_side_effect_with_deps(&(self.library_id, self.slim), move |(id, _)| {
            bytes.set(None);
            let Some(id) = *id else {
                return;
            };
            let Ok(path) = library_skin_path(id) else {
                return;
            };
            spawn(async move {
                if let Ok(raw) = tokio::fs::read(path).await {
                    bytes.set(Some(Bytes::from(raw)));
                }
            });
        });

        let loaded = bytes.read().clone();
        let (uuid, skin) = match (loaded, self.account_id) {
            (Some(bytes), _) => (String::new(), Some((bytes, self.slim))),
            (None, Some(account_id)) => (account_id.to_string(), None),
            (None, None) => {
                let (bytes, slim) = default_skin(&self.username);
                (String::new(), Some((bytes, slim)))
            }
        };

        PlayerModel::new(uuid)
            .skin(skin)
            .draggable(true)
            .yaw(0.55)
            .width(Size::fill())
            .height(Size::fill())
    }
}

fn default_skin(username: &str) -> (Bytes, bool) {
    let name = if username.trim().is_empty() {
        "Player"
    } else {
        username
    };
    let uuid = offline_uuid(name).to_string();
    let slim = java_string_hash(&uuid) & 1 == 1;
    let asset = if slim { "alex.png" } else { "steve.png" };
    (AppAssets::get_bytes(asset).unwrap_or_default(), slim)
}

fn java_string_hash(s: &str) -> i32 {
    let mut h: i32 = 0;
    for c in s.encode_utf16() {
        h = h.wrapping_mul(31).wrapping_add(c as i32);
    }
    h
}

fn account_preview(account: &MinecraftAccount) -> Element {
    rect()
        .horizontal()
        .width(Size::fill())
        .spacing(12.)
        .cross_align(Alignment::Center)
        .padding(Gaps::new_symmetric(10., 14.))
        .corner_radius(rounded(12.))
        .background(colors::page_elevated())
        .border(border_all_color(1., colors::component_border()))
        .child(
            Avatar::new(account.id.to_string())
                .width(Size::px(44.))
                .height(Size::px(44.)),
        )
        .child(
            rect()
                .vertical()
                .width(Size::flex(1.0))
                .spacing(3.)
                .child(
                    label()
                        .text(account.username.clone())
                        .font_size(text_size(15.))
                        .font_weight(FontWeight::SEMI_BOLD)
                        .color(colors::fg_primary()),
                )
                .child(
                    label()
                        .text(t("oneclient.settings.accounts.kind.offline"))
                        .font_size(text_size(11.))
                        .color(colors::fg_secondary()),
                ),
        )
        .into_element()
}

fn nickname_form(username: State<String>, name: &str, valid: bool, has_account: bool) -> Element {
    let mut form = rect()
        .vertical()
        .width(Size::fill())
        .spacing(6.)
        .child(
            label()
                .text(t("oneclient.onboarding.account.username"))
                .font_size(text_size(11.))
                .font_weight(FontWeight::MEDIUM)
                .color(colors::fg_secondary()),
        )
        .child(
            TextInput::new(username)
                .placeholder(t("oneclient.onboarding.account.username_placeholder")),
        );

    if !has_account && !valid && !name.is_empty() {
        form = form.child(
            label()
                .text(t("oneclient.onboarding.account.username_hint"))
                .font_size(text_size(11.))
                .color(colors::fg_secondary()),
        );
    }

    form.into_element()
}

fn skin_row(
    id: Uuid,
    skin: &LibrarySkin,
    active: bool,
    mut selected: State<Option<Uuid>>,
) -> Element {
    let (border, background) = if active {
        (colors::brand(), colors::brand().with_a(24))
    } else {
        (colors::component_border(), Color::TRANSPARENT)
    };

    rect()
        .horizontal()
        .width(Size::fill())
        .content(Content::Flex)
        .cross_align(Alignment::Center)
        .spacing(10.)
        .padding(Gaps::new_symmetric(6., 8.))
        .corner_radius(rounded(10.))
        .background(background)
        .border(border_all_color(1., border))
        .a11y_role(AccessibilityRole::Button)
        .cursor(CursorIcon::Pointer)
        .on_press(move |_| selected.set(Some(id)))
        .child(
            rect()
                .width(Size::px(38.))
                .height(Size::px(38.))
                .corner_radius(rounded(8.))
                .overflow(Overflow::Clip)
                .background(colors::component_bg())
                .maybe_child(
                    oneclient_core::library_head_path(id)
                        .ok()
                        .map(|path| LibraryHead { path }),
                ),
        )
        .child(
            rect()
                .vertical()
                .width(Size::flex(1.0))
                .spacing(2.)
                .child(
                    label()
                        .text(skin.name.clone())
                        .font_size(text_size(13.))
                        .font_weight(FontWeight::MEDIUM)
                        .max_lines(1)
                        .color(colors::fg_primary()),
                )
                .child(
                    label()
                        .text(match skin.model {
                            SkinModel::Classic => t("oneclient.skins.model.classic"),
                            SkinModel::Slim => t("oneclient.skins.model.slim"),
                        })
                        .font_size(text_size(10.))
                        .color(colors::fg_secondary()),
                ),
        )
        .maybe_child(active.then(|| Icon::new(IconType::Check).size(15.)))
        .into_element()
}

fn empty_library() -> Element {
    rect()
        .vertical()
        .width(Size::fill())
        .spacing(4.)
        .padding(Gaps::new_all(14.))
        .corner_radius(rounded(12.))
        .background(colors::page_elevated())
        .border(border_all_color(1., colors::component_border()))
        .child(
            label()
                .text(t("oneclient.onboarding.skin.empty.title"))
                .font_size(text_size(13.))
                .font_weight(FontWeight::SEMI_BOLD)
                .color(colors::fg_primary()),
        )
        .child(
            label()
                .text(t("oneclient.onboarding.skin.empty.body"))
                .font_size(text_size(11.))
                .max_lines(4)
                .color(colors::fg_secondary()),
        )
        .into_element()
}

#[derive(PartialEq)]
struct LibraryHead {
    path: std::path::PathBuf,
}

impl Component for LibraryHead {
    fn render(&self) -> impl IntoElement {
        let handle = use_state(|| None::<ImageHandle>);
        use_side_effect_with_deps(&self.path, {
            let mut handle = handle;
            let path = self.path.clone();
            move |_| {
                handle.set(None);
                let path = path.clone();
                spawn(async move {
                    if let Ok(raw) = tokio::fs::read(&path).await {
                        let bytes = Bytes::from(raw);
                        if let Some(image) = crate::components::decode_local_image(&bytes) {
                            handle.set(Some(image));
                        }
                    }
                });
            }
        });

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

fn mutation_err_text<M>(mutation: &UseMutation<M>) -> Option<String>
where
    M: MutationCapability,
    M::Err: std::fmt::Display,
{
    match &*mutation.read().state() {
        MutationStateData::Settled { res: Err(err), .. } => Some(err.to_string()),
        MutationStateData::Loading {
            res: Some(Err(err)),
        } => Some(err.to_string()),
        _ => None,
    }
}
