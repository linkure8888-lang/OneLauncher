use std::sync::{Arc, OnceLock};

use freya::prelude::*;
use freya::router::*;

use oneclient_common::constants::DISCORD_URL;
use oneclient_common::domain::ContentType;
use oneclient_events::{CrashFix, CrashRemedy, GameCrash};

use crate::Route;
use crate::components::{Button, Icon, IconType, OVERLAY_BASE_LEVEL, OverlayPopup, ScrollArea};
use crate::hooks::{
    ClusterAction, cluster_content_items, use_cluster_content, use_cluster_mutation, use_dispatch,
    use_link_confirm,
};
use crate::i18n::{t, tf};
use crate::theme;
use crate::theme::{colors, rounded, text_size};
use crate::utils::format_durations;

mod cause;
mod markup;
mod mods;

use cause::{CrashCauseCard, diagnosis_height};
use markup::{SegmentStyle, display_line, host_of, links_in, resolve_placeholders, segments};
use mods::{mods_card, mods_height};

const DISCORD_BG: Color = Color::from_argb(46, 43, 75, 255);
const DISCORD_BORDER: Color = Color::from_argb(120, 43, 75, 255);

const MAX_LINK_CHIPS: usize = 3;

const CHAR_W_TEXT: f32 = 7.8;
const CHAR_W_MONO: f32 = 7.3;
const FIX_LINE_H: f32 = 20.;

const V_SCROLLBAR_W: f32 = 16.;
const H_SCROLLBAR_H: f32 = 14.;

const DIALOG_W: f32 = 560.;
const DIALOG_PADDING: f32 = 24.;
const DIALOG_SPACING: f32 = 16.;
const BODY_SPACING: f32 = 16.;
const CARD_PADDING: f32 = 12.;
const CARD_SPACING: f32 = 8.;
const FIXES_SPACING: f32 = 10.;

const HEADER_H: f32 = 26.;
const SUBTITLE_H: f32 = 18.;
const ACTIONS_H: f32 = 32.;
const DISCORD_H: f32 = 68.;
const KIND_LABEL_H: f32 = 14.;
const SUGGESTIONS_LABEL_H: f32 = 14.;
const LINK_ROW_H: f32 = 26.;
const CAUSE_LINE_H: f32 = 18.;
const CAUSE_CHARS_PER_LINE: f32 = 66.;
const EXCERPT_LINE_H: f32 = 17.;
const SUSPECT_HINT_H: f32 = 16.;
const SUSPECT_ROW_H: f32 = 30.;
const SUSPECT_ROW_SPACING: f32 = 4.;

#[derive(PartialEq)]
pub struct CrashDialog {
    pub crash: Arc<GameCrash>,
}

impl Component for CrashDialog {
    fn render(&self) -> impl IntoElement {
        let crash = Arc::clone(&self.crash);
        let cluster_id = crash.cluster_id;
        let dispatch = use_dispatch();
        let confirm = use_link_confirm();

        let close = dispatch.clone();
        let outside_close = dispatch.clone();

        OverlayPopup::new()
            .overlay_level(OVERLAY_BASE_LEVEL + 2)
            .on_close(move |_| close.dismiss_game_crash(cluster_id))
            .child(
                rect()
                    .width(Size::window_percent(100.))
                    .height(Size::window_percent(100.))
                    .center()
                    .on_press(move |_| outside_close.dismiss_game_crash(cluster_id))
                    .child(
                        rect()
                            .vertical()
                            .width(Size::px(DIALOG_W))
                            .height(Size::px(dialog_height(&crash)))
                            .max_height(Size::window_percent(92.))
                            .content(Content::Flex)
                            .overflow(Overflow::Clip)
                            .background(colors::page_elevated())
                            .corner_radius(rounded(16.))
                            .padding(Gaps::new_all(DIALOG_PADDING))
                            .spacing(DIALOG_SPACING)
                            .border(crate::ui::border_all_color(1., colors::component_border()))
                            .on_press(|e: Event<PressEventData>| e.stop_propagation())
                            .child(header(&crash))
                            .child(subtitle(&crash))
                            .child(body(&crash, confirm))
                            .child(discord_card(confirm))
                            .child(actions(&crash, dispatch)),
                    ),
            )
    }
}

fn header(crash: &GameCrash) -> impl IntoElement {
    rect()
        .horizontal()
        .cross_align(Alignment::Center)
        .spacing(10.)
        .child(
            Icon::new(IconType::AlertTriangle)
                .size(20.)
                .color(colors::danger()),
        )
        .child(
            label()
                .text(match crash.cause_id {
                    Some(id) => cause::cause_title(id),
                    None => crash.title.clone(),
                })
                .font_size(text_size(18.))
                .font_weight(FontWeight::SEMI_BOLD)
                .width(Size::fill())
                .max_lines(2)
                .color(colors::fg_primary()),
        )
}

fn subtitle(crash: &GameCrash) -> impl IntoElement {
    let mut parts = vec![crash.cluster_name.clone()];
    if !crash.exit.is_empty() {
        parts.push(crash.exit.clone());
    }
    if crash.played_secs > 0 {
        parts.push(tf(
            "oneclient.components.crash_dialog.played_for",
            &[&format_durations(crash.played_secs as i64)],
        ));
    }

    label()
        .text(parts.join("  ·  "))
        .font_size(text_size(12.))
        .width(Size::fill())
        .max_lines(2)
        .color(colors::fg_secondary())
}

enum Block<'a> {
    Suspects,
    Diagnosis,
    Cause(&'a str),
    Mods,
    Fixes,
    Excerpt,
}

impl Block<'_> {
    fn height(&self, crash: &GameCrash) -> f32 {
        match self {
            Self::Suspects => suspects_height(crash),
            Self::Diagnosis => diagnosis_height(crash),
            Self::Cause(cause) => CARD_PADDING * 2. + wrapped_lines(cause) * CAUSE_LINE_H,
            Self::Mods => mods_height(crash),
            Self::Fixes => fixes_height(crash),
            Self::Excerpt => excerpt_height(crash.excerpt.len()),
        }
    }

    fn element(&self, crash: &GameCrash, confirm: State<Option<String>>) -> Element {
        match self {
            Self::Suspects => suspects_card(crash),
            Self::Diagnosis => CrashCauseCard {
                cluster_id: crash.cluster_id,
                cause_id: crash.cause_id.expect("a diagnosis block has a cause id"),
                detail: crash.cause_detail.clone(),
                game_dir: crash.game_dir.clone(),
                mod_issues: crash.mod_issues.clone(),
                remedy: crash.remedy,
            }
            .into_element(),
            Self::Cause(cause) => cause_card(cause),
            Self::Mods => mods_card(crash),
            Self::Fixes => fixes_section(crash, confirm),
            Self::Excerpt => excerpt_box(crash),
        }
    }
}

fn blocks(crash: &GameCrash) -> Vec<Block<'_>> {
    let mut blocks = Vec::new();

    if !crash.suspects.is_empty() {
        blocks.push(Block::Suspects);
    }
    if crash.cause_id.is_some() {
        blocks.push(Block::Diagnosis);
    }
    if crash.mod_issues.is_empty() {
        if crash.cause_id.is_none()
            && let Some(cause) = &crash.cause
        {
            blocks.push(Block::Cause(cause));
        }
    } else {
        blocks.push(Block::Mods);
    }
    if !crash.fixes.is_empty() {
        blocks.push(Block::Fixes);
    }
    if !crash.excerpt.is_empty() {
        blocks.push(Block::Excerpt);
    }

    blocks
}

fn body(crash: &GameCrash, confirm: State<Option<String>>) -> impl IntoElement {
    let elements = blocks(crash)
        .into_iter()
        .map(|block| block.element(crash, confirm));

    ScrollArea::new()
        .width(Size::fill())
        .height(Size::flex(1.0))
        .spacing(BODY_SPACING)
        .padding(Gaps::new(0., V_SCROLLBAR_W, 0., 0.))
        .children(elements)
}

fn dialog_height(crash: &GameCrash) -> f32 {
    let blocks = blocks(crash);
    let body = blocks.iter().map(|block| block.height(crash)).sum::<f32>()
        + stacked(blocks.len(), BODY_SPACING);

    DIALOG_PADDING * 2. + HEADER_H + SUBTITLE_H + body + DISCORD_H + ACTIONS_H + DIALOG_SPACING * 4.
}

fn stacked(count: usize, spacing: f32) -> f32 {
    spacing * count.saturating_sub(1) as f32
}

fn wrapped_lines(text: &str) -> f32 {
    (text.chars().count() as f32 / CAUSE_CHARS_PER_LINE)
        .ceil()
        .max(1.)
}

fn suspects_height(crash: &GameCrash) -> f32 {
    let rows = crash.suspects.len().max(1) as f32;

    CARD_PADDING * 2.
        + KIND_LABEL_H
        + CARD_SPACING
        + rows * SUSPECT_ROW_H
        + SUSPECT_ROW_SPACING * (rows - 1.).max(0.)
        + CARD_SPACING
        + SUSPECT_HINT_H
}

fn excerpt_height(lines: usize) -> f32 {
    CARD_PADDING * 2. + lines as f32 * EXCERPT_LINE_H + H_SCROLLBAR_H
}

fn fixes_height(crash: &GameCrash) -> f32 {
    let cards: f32 = crash
        .fixes
        .iter()
        .map(|fix| fix_card_height(fix, crash.game_dir.as_deref()))
        .sum();

    let stack = cards + stacked(crash.fixes.len(), FIXES_SPACING);

    if crash.fixes.len() == 1 {
        stack
    } else {
        stack + SUGGESTIONS_LABEL_H + FIXES_SPACING
    }
}

fn fix_card_height(fix: &CrashFix, game_dir: Option<&str>) -> f32 {
    let resolved = resolve_placeholders(&fix.text, game_dir);
    let lines = resolved
        .lines()
        .filter(|line| !line.trim().is_empty())
        .count();

    let mut height = CARD_PADDING * 2. + KIND_LABEL_H;
    if lines > 0 {
        height += CARD_SPACING + lines as f32 * FIX_LINE_H + H_SCROLLBAR_H;
    }
    if !links_in(&resolved).is_empty() {
        height += CARD_SPACING + LINK_ROW_H;
    }

    height
}

fn card() -> Rect {
    rect()
        .vertical()
        .width(Size::fill())
        .padding(Gaps::new_all(CARD_PADDING))
        .corner_radius(rounded(8.))
        .background(colors::component_bg())
        .border(crate::ui::border_all_color(1., colors::component_border()))
}

fn clip_box(height: f32) -> Rect {
    rect()
        .width(Size::fill())
        .height(Size::px(height))
        .overflow(Overflow::Clip)
}

fn content_width(lines: &[String], char_w: f32, padding: f32) -> f32 {
    let longest = lines
        .iter()
        .map(|line| line.chars().count())
        .max()
        .unwrap_or(0);

    longest as f32 * char_w + padding
}

fn cause_card(cause: &str) -> Element {
    card()
        .child(
            label()
                .text(cause.to_string())
                .font_size(text_size(13.))
                .width(Size::fill())
                .color(colors::fg_primary()),
        )
        .into_element()
}

fn suspects_card(crash: &GameCrash) -> Element {
    CrashSuspects {
        cluster_id: crash.cluster_id,
        suspects: crash.suspects.clone(),
    }
    .into_element()
}

#[derive(PartialEq)]
struct CrashSuspects {
    cluster_id: i64,
    suspects: Vec<String>,
}

impl Component for CrashSuspects {
    fn render(&self) -> impl IntoElement {
        let content = use_cluster_content(self.cluster_id, ContentType::Mod);
        let installed = cluster_content_items(&content);

        let rows: Vec<Element> = self
            .suspects
            .iter()
            .map(|suspect| {
                let matched = installed.iter().find(|info| matches_suspect(suspect, info));
                let name = matched
                    .and_then(|info| info.display_name.clone())
                    .unwrap_or_else(|| suspect.clone());
                CrashSuspectRow {
                    cluster_id: self.cluster_id,
                    name,
                    hash: matched.map(|info| info.hash.clone()),
                    enabled: matched.is_some_and(|info| info.enabled),
                }
                .into_element()
            })
            .collect();

        card()
            .spacing(CARD_SPACING)
            .child(
                label()
                    .text(t("oneclient.components.crash_dialog.suspects.title"))
                    .font_size(text_size(10.))
                    .font_weight(FontWeight::SEMI_BOLD)
                    .color(colors::danger()),
            )
            .children(rows)
            .child(
                label()
                    .text(t("oneclient.components.crash_dialog.suspects.hint"))
                    .font_size(text_size(11.))
                    .width(Size::fill())
                    .max_lines(1)
                    .color(colors::fg_secondary()),
            )
            .into_element()
    }
}

fn matches_suspect(suspect: &str, info: &oneclient_core::LinkedArtifactInfo) -> bool {
    let needle = suspect.to_lowercase();
    let name = info
        .display_name
        .as_deref()
        .unwrap_or_default()
        .to_lowercase();
    let id = info
        .project_id
        .as_deref()
        .unwrap_or_default()
        .to_lowercase();
    (!name.is_empty() && needle.contains(&name)) || (!id.is_empty() && needle.contains(&id))
}

#[derive(PartialEq)]
struct CrashSuspectRow {
    cluster_id: i64,
    name: String,
    hash: Option<String>,
    enabled: bool,
}

impl Component for CrashSuspectRow {
    fn render(&self) -> impl IntoElement {
        let cluster = use_cluster_mutation();
        let cluster_id = self.cluster_id;
        let disable = self.hash.clone().filter(|_| self.enabled).map(|hash| {
            Button::new()
                .secondary()
                .small()
                .on_press(move |_| {
                    cluster.mutate(ClusterAction::SetArtifactEnabled {
                        cluster_id,
                        hash: hash.clone(),
                        enabled: false,
                    });
                })
                .text(t("oneclient.components.crash_dialog.suspects.disable"))
                .into_element()
        });

        rect()
            .horizontal()
            .width(Size::fill())
            .height(Size::px(SUSPECT_ROW_H))
            .cross_align(Alignment::Center)
            .spacing(8.)
            .child(
                Icon::new(IconType::AlertTriangle)
                    .size(14.)
                    .color(colors::danger()),
            )
            .child(
                label()
                    .text(self.name.clone())
                    .font_size(text_size(13.))
                    .width(Size::flex(1.0))
                    .max_lines(1)
                    .text_overflow(TextOverflow::Ellipsis)
                    .color(colors::fg_primary()),
            )
            .maybe_child(disable)
            .maybe_child((self.hash.is_some() && !self.enabled).then(|| {
                label()
                    .text(t("oneclient.components.crash_dialog.suspects.disabled"))
                    .font_size(text_size(11.))
                    .color(colors::fg_secondary())
            }))
            .into_element()
    }
}

fn fixes_section(crash: &GameCrash, confirm: State<Option<String>>) -> Element {
    let mut cards: Vec<Element> = crash
        .fixes
        .iter()
        .map(|fix| fix_card(fix, crash.game_dir.as_deref(), confirm))
        .collect();

    if cards.len() == 1 {
        return cards.remove(0);
    }

    rect()
        .vertical()
        .width(Size::fill())
        .spacing(FIXES_SPACING)
        .child(
            label()
                .text(tf(
                    "oneclient.components.crash_dialog.suggestions",
                    &[&cards.len()],
                ))
                .font_size(text_size(11.))
                .font_weight(FontWeight::SEMI_BOLD)
                .color(colors::fg_secondary()),
        )
        .children(cards)
        .into_element()
}

fn fix_card(fix: &CrashFix, game_dir: Option<&str>, confirm: State<Option<String>>) -> Element {
    let resolved = resolve_placeholders(&fix.text, game_dir);
    let links = links_in(&resolved);

    let mut fix = card().spacing(CARD_SPACING).child(
        label()
            .text(fix.kind.clone())
            .font_size(text_size(10.))
            .font_weight(FontWeight::SEMI_BOLD)
            .color(colors::brand()),
    );

    let lines: Vec<String> = resolved
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(display_line)
        .collect();

    if !lines.is_empty() {
        let content_w = content_width(&lines, CHAR_W_TEXT, 8.);
        let height = lines.len() as f32 * FIX_LINE_H + H_SCROLLBAR_H;

        fix = fix.child(
            clip_box(height).child(
                ScrollArea::new()
                    .horizontal(content_w)
                    .width(Size::fill())
                    .height(Size::px(height))
                    .children(lines.iter().map(|line| fix_line(line, content_w))),
            ),
        );
    }

    if !links.is_empty() {
        let mut row = rect()
            .horizontal()
            .width(Size::fill())
            .spacing(CARD_SPACING);
        for url in links.into_iter().take(MAX_LINK_CHIPS) {
            row = row.child(link_chip(url, confirm));
        }
        fix = fix.child(row);
    }

    fix.into_element()
}

fn fix_line(line: &str, content_w: f32) -> Element {
    let mut text = paragraph()
        .width(Size::px(content_w))
        .height(Size::px(FIX_LINE_H))
        .max_lines(1)
        .font_size(text_size(13.));

    for segment in segments(line) {
        let span = Span::new(segment.text);
        text = text.span(match segment.style {
            SegmentStyle::Plain => span.color(colors::fg_primary()),
            SegmentStyle::Code => span
                .font_family(theme::mono_font())
                .font_size(text_size(12.))
                .color(colors::code_info()),
            SegmentStyle::Link => span
                .color(colors::code_info())
                .text_decoration(TextDecoration::Underline),
        });
    }

    text.into_element()
}

fn link_chip(url: String, mut confirm: State<Option<String>>) -> impl IntoElement {
    let target = url.clone();

    Button::new()
        .secondary()
        .small()
        .on_press(move |_| confirm.set(Some(target.clone())))
        .child(Icon::new(IconType::LinkExternal01).size(12.))
        .text(host_of(&url))
}

fn discord_card(mut confirm: State<Option<String>>) -> impl IntoElement {
    rect()
        .horizontal()
        .width(Size::fill())
        .cross_align(Alignment::Center)
        .spacing(12.)
        .content(Content::Flex)
        .padding(Gaps::new_all(14.))
        .corner_radius(rounded(10.))
        .background(DISCORD_BG)
        .border(crate::ui::border_all_color(1., DISCORD_BORDER))
        .child(
            Icon::new(IconType::MessageTextSquare01)
                .size(22.)
                .color(colors::brand()),
        )
        .child(
            rect()
                .vertical()
                .width(Size::flex(1.0))
                .spacing(2.)
                .child(
                    label()
                        .text(t("oneclient.components.crash_dialog.discord.title"))
                        .font_size(text_size(14.))
                        .font_weight(FontWeight::SEMI_BOLD)
                        .max_lines(1)
                        .width(Size::fill())
                        .color(colors::fg_primary()),
                )
                .child(
                    label()
                        .text(t("oneclient.components.crash_dialog.discord.body"))
                        .font_size(text_size(12.))
                        .width(Size::fill())
                        .color(colors::fg_secondary()),
                ),
        )
        .child(
            Button::new()
                .primary()
                .on_press(move |_| confirm.set(Some(DISCORD_URL.to_string())))
                .child(Icon::new(IconType::LinkExternal01).size(14.))
                .text(t("oneclient.components.crash_dialog.discord.join")),
        )
}

fn excerpt_box(crash: &GameCrash) -> Element {
    let cleaned: Vec<String> = crash
        .excerpt
        .iter()
        .map(|line| display_line(line))
        .collect();
    let content_w = content_width(&cleaned, CHAR_W_MONO, V_SCROLLBAR_W);
    let height = excerpt_height(cleaned.len());

    let lines: Vec<Element> = cleaned
        .into_iter()
        .map(|line| {
            label()
                .text(line)
                .font_family(theme::mono_font())
                .font_size(text_size(12.))
                .width(Size::px(content_w))
                .max_lines(1)
                .color(colors::fg_primary())
                .into_element()
        })
        .collect();

    clip_box(height)
        .background(colors::page())
        .corner_radius(rounded(8.))
        .padding(Gaps::new_all(CARD_PADDING))
        .child(
            ScrollArea::new()
                .horizontal(content_w)
                .width(Size::fill())
                .height(Size::fill())
                .padding(Gaps::new(0., 0., H_SCROLLBAR_H, 0.))
                .children(lines),
        )
        .into_element()
}

fn actions(crash: &GameCrash, dispatch: crate::Actions) -> impl IntoElement {
    let cluster_id = crash.cluster_id;
    let close = dispatch.clone();

    let report = crash_report_text(crash);
    let mut row = rect()
        .horizontal()
        .width(Size::fill())
        .main_align(Alignment::End)
        .cross_align(Alignment::Center)
        .spacing(10.)
        .child(copy_report_button(report, dispatch.clone()))
        .child(logs_button(cluster_id, dispatch.clone()));

    // A recognised cause carries its own fix button inside the cause card.
    if crash.cause_id.is_none()
        && let Some(remedy) = crash.remedy
    {
        row = row.child(remedy_button(
            remedy,
            cluster_id,
            crash.game_dir.clone(),
            dispatch.clone(),
        ));
    }

    row.child(
        Button::new()
            .ghost()
            .on_press(move |_| close.dismiss_game_crash(cluster_id))
            .text(t("oneclient.common.close")),
    )
}

fn copy_report_button(report: String, dispatch: crate::Actions) -> Button {
    Button::new()
        .secondary()
        .on_press(move |_| {
            if let Err(err) = freya::text_edit::Clipboard::set(report.clone()) {
                tracing::warn!("crash summary copy failed: {err:?}");
                dispatch
                    .notify(t("oneclient.components.button.copy_failed.title"))
                    .body(t("oneclient.components.button.copy_failed.body"))
                    .error()
                    .toast_only()
                    .send();
            } else {
                dispatch
                    .notify(t("oneclient.components.button.copied"))
                    .body(t("oneclient.components.crash_dialog.report.copied"))
                    .info()
                    .icon(IconType::ClipboardCheck)
                    .toast_only()
                    .send();
            }
        })
        .child(Icon::new(IconType::Copy01).size(14.))
        .text(t("oneclient.components.crash_dialog.copy_report"))
}

fn redact_user_paths(text: &str) -> String {
    static USER_PATH: OnceLock<regex::Regex> = OnceLock::new();
    USER_PATH
        .get_or_init(|| {
            regex::Regex::new(
                r#"(?i)(?:\"[a-z]:[\\/](?:users|documents and settings)[\\/][^\"]*\"|'[a-z]:[\\/](?:users|documents and settings)[\\/][^']*'|[a-z]:[\\/](?:users|documents and settings)[\\/][^\\/:\"'<>]+(?:[\\/][^\s\"'<>]*)?|\"/(?:home|users)/[^\"]*\"|'/(?:home|users)/[^']*'|/(?:home|users)/[^/\"'<>]+(?:/[^\s\"'<>]*)?)"#,
            )
            .expect("the user-path redaction pattern is valid")
        })
        .replace_all(text, "<user-path>")
        .into_owned()
}

fn crash_report_text(crash: &GameCrash) -> String {
    let mut lines = vec![
        t("oneclient.components.crash_dialog.report.title").to_string(),
        redact_user_paths(&crash.title),
    ];
    if !crash.exit.is_empty() {
        lines.push(format!(
            "{}: {}",
            t("oneclient.components.crash_dialog.report.exit"),
            redact_user_paths(&crash.exit)
        ));
    }
    if let Some(cause) = &crash.cause {
        lines.push(format!(
            "{}: {}",
            t("oneclient.components.crash_dialog.report.cause"),
            redact_user_paths(cause)
        ));
    }
    if !crash.suspects.is_empty() {
        lines.push(format!(
            "{}: {}",
            t("oneclient.components.crash_dialog.report.suspects"),
            redact_user_paths(&crash.suspects.join(", "))
        ));
    }
    lines.push(format!(
        "{}: {}",
        t("oneclient.components.crash_dialog.report.instance"),
        redact_user_paths(&crash.cluster_name)
    ));
    lines.join("\n")
}

fn logs_button(cluster_id: i64, dispatch: crate::Actions) -> impl IntoElement {
    Button::new()
        .secondary()
        .on_press(move |_| {
            dispatch.dismiss_game_crash(cluster_id);
            let _ = RouterContext::get().push(Route::ClusterLogs { cluster_id });
        })
        .child(Icon::new(IconType::Terminal).size(14.))
        .text(t("oneclient.components.crash_dialog.view_logs"))
}

fn remedy_button(
    remedy: CrashRemedy,
    cluster_id: i64,
    game_dir: Option<String>,
    dispatch: crate::Actions,
) -> Button {
    Button::new()
        .secondary()
        .on_press(move |_| {
            let route = match remedy {
                CrashRemedy::VerifyFiles => {
                    dispatch.repair_cluster(cluster_id);
                    return;
                }
                CrashRemedy::RaiseMemory => Route::ClusterSettings { cluster_id },
                CrashRemedy::OpenJavaSettings => Route::SettingsJava {},
                CrashRemedy::OpenMods => Route::ClusterMods { cluster_id },
                CrashRemedy::OpenCrashReports | CrashRemedy::OpenConfigFolder => {
                    dispatch.dismiss_game_crash(cluster_id);
                    let folder = if matches!(remedy, CrashRemedy::OpenCrashReports) {
                        "crash-reports"
                    } else {
                        "config"
                    };

                    if let Some(dir) = game_dir.as_deref() {
                        let base = std::path::Path::new(dir);
                        let folder = base.join(folder);
                        // The game only creates crash-reports after its first crash.
                        let path = if folder.is_dir() {
                            folder
                        } else {
                            base.to_path_buf()
                        };
                        crate::platform::open_path(&path.to_string_lossy());
                    } else {
                        let fallback = if matches!(remedy, CrashRemedy::OpenCrashReports) {
                            Route::ClusterLogs { cluster_id }
                        } else {
                            Route::ClusterSettings { cluster_id }
                        };
                        let _ = RouterContext::get().push(fallback);
                    }

                    return;
                }
            };

            dispatch.dismiss_game_crash(cluster_id);
            let _ = RouterContext::get().push(route);
        })
        .child(
            Icon::new(match remedy {
                CrashRemedy::VerifyFiles => IconType::FolderCheck,
                CrashRemedy::RaiseMemory | CrashRemedy::OpenJavaSettings => IconType::Settings01,
                CrashRemedy::OpenMods => IconType::DotsGrid,
                CrashRemedy::OpenCrashReports => IconType::File02,
                CrashRemedy::OpenConfigFolder => IconType::Folder,
            })
            .size(14.),
        )
        .text(match remedy {
            CrashRemedy::VerifyFiles => t("oneclient.components.crash_dialog.remedy.verify"),
            CrashRemedy::RaiseMemory => t("oneclient.components.crash_dialog.remedy.memory"),
            CrashRemedy::OpenJavaSettings => t("oneclient.components.crash_dialog.remedy.java"),
            CrashRemedy::OpenMods => t("oneclient.components.crash_dialog.remedy.mods"),
            CrashRemedy::OpenCrashReports => {
                t("oneclient.components.crash_dialog.remedy.crash_reports")
            }
            CrashRemedy::OpenConfigFolder => t("oneclient.components.crash_dialog.remedy.config"),
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn crash() -> GameCrash {
        GameCrash {
            cluster_id: 1,
            cluster_name: "Skyblock".to_string(),
            title: "Minecraft ran out of memory".to_string(),
            exit: "exit code: 1".to_string(),
            played_secs: 252,
            cause: None,
            cause_id: None,
            cause_detail: None,
            suspects: Vec::new(),
            remedy: None,
            fixes: Vec::new(),
            excerpt: Vec::new(),
            game_dir: None,
            mod_issues: Vec::new(),
        }
    }

    fn fix(text: &str) -> CrashFix {
        CrashFix {
            text: text.to_string(),
            kind: "Solution".to_string(),
        }
    }

    #[test]
    fn the_copyable_crash_summary_includes_diagnosis_without_raw_logs_or_paths() {
        let mut crash = crash();
        crash.cause =
            Some("Out of memory in C:\\Users\\player\\.minecraft\\mods\\bad.jar".to_string());
        crash.exit = "error in /home/player/.minecraft/logs/latest.log".to_string();
        crash.suspects = vec!["Example Mod".to_string()];
        crash.game_dir = Some("C:/Users/player/.minecraft".to_string());

        let report = crash_report_text(&crash);

        assert!(report.contains("Out of memory"));
        assert!(report.contains("Example Mod"));
        assert!(report.contains("Skyblock"));
        assert!(!report.contains(".minecraft"));
        assert!(!report.contains("/home/player"));
        assert!(report.contains("<user-path>"));

        crash.cause = Some(
            r#"Failed at "C:\Users\Player Name\.minecraft\logs\latest.log" and /home/Player Name/.minecraft/logs/latest.log"#.to_string(),
        );
        let report = crash_report_text(&crash);
        assert!(!report.contains("Player Name"));
        assert!(!report.contains(".minecraft"));
    }

    #[test]
    fn a_known_cause_replaces_the_raw_english_paragraph() {
        let mut crash = crash();
        crash.cause = Some("The game asked for more memory.".to_string());
        crash.cause_id = Some(oneclient_events::CrashCauseId::OutOfMemory);
        crash.remedy = Some(CrashRemedy::RaiseMemory);

        let shown = blocks(&crash);

        assert!(shown.iter().any(|block| matches!(block, Block::Diagnosis)));
        assert!(!shown.iter().any(|block| matches!(block, Block::Cause(_))));
        assert!(diagnosis_height(&crash) > 0.);
    }

    #[test]
    fn the_mod_rows_replace_the_description() {
        let mut with_mods = crash();
        with_mods.cause = Some("Iris needs sodium.".to_string());
        with_mods.mod_issues = vec![oneclient_events::CrashModIssue {
            kind: oneclient_events::CrashModIssueKind::Missing,
            target: oneclient_events::CrashMod {
                name: "sodium".to_string(),
                id: Some("sodium".to_string()),
                version: None,
                note: "Not installed".to_string(),
                hash: None,
                bundled_in: None,
                action: None,
            },
            sources: Vec::new(),
        }];

        let shown = blocks(&with_mods);
        assert!(shown.iter().any(|block| matches!(block, Block::Mods)));
        assert!(!shown.iter().any(|block| matches!(block, Block::Cause(_))));

        let mut without_mods = crash();
        without_mods.cause = Some("The game asked for more memory.".to_string());
        assert!(
            blocks(&without_mods)
                .iter()
                .any(|block| matches!(block, Block::Cause(_)))
        );
    }

    #[test]
    fn every_block_adds_to_the_measured_height() {
        let bare = dialog_height(&crash());

        let mut with_cause = crash();
        with_cause.cause = Some("The game asked for more memory than it was allowed.".to_string());
        assert!(dialog_height(&with_cause) > bare);

        let mut with_fix = crash();
        with_fix.fixes = vec![fix("Raise the memory allocation")];
        assert!(dialog_height(&with_fix) > bare);

        let mut with_excerpt = crash();
        with_excerpt.excerpt = vec!["at net.minecraft.client.Minecraft.run".to_string(); 20];
        assert!(dialog_height(&with_excerpt) > bare + 20. * EXCERPT_LINE_H);

        let mut with_suspects = crash();
        with_suspects.suspects = vec!["Biomes O' Plenty (biomesoplenty)".to_string()];
        assert!(dialog_height(&with_suspects) > bare);
    }

    #[test]
    fn a_long_suspect_list_is_measured_row_by_row() {
        let mut many = crash();
        many.suspects = vec!["Some Very Long Mod Name (someverylongmodname)".to_string(); 6];

        let rows = 6.;
        assert_eq!(
            suspects_height(&many),
            CARD_PADDING * 2.
                + KIND_LABEL_H
                + CARD_SPACING
                + rows * SUSPECT_ROW_H
                + SUSPECT_ROW_SPACING * (rows - 1.)
                + CARD_SPACING
                + SUSPECT_HINT_H
        );
    }

    #[test]
    fn a_full_crash_measures_past_the_smallest_window() {
        let mut full = crash();
        full.cause = Some("x".repeat(140));
        full.fixes = vec![
            fix("Remove the mod"),
            fix("Update it: https://modrinth.com/mod/scc"),
            fix("Line one\nLine two\nLine three"),
        ];
        full.excerpt = vec!["at java.util.zip.ZipFile.open".to_string(); 27];

        assert!(
            dialog_height(&full) > 552.,
            "{} fits in the 800x600 minimum window, so the body would not scroll",
            dialog_height(&full)
        );
    }
}
