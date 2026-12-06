use freya::prelude::*;
use oneclient_events::{CrashCauseId, CrashModIssue, CrashRemedy, GameCrash};

use crate::components::{Button, Icon, IconType};
use crate::hooks::{ClusterAction, use_cluster_mutation, use_dispatch};
use crate::i18n::{t, tf};
use crate::theme::{colors, text_size};

use super::{
    ACTIONS_H, CARD_PADDING, CARD_SPACING, CAUSE_LINE_H, KIND_LABEL_H, card, remedy_button,
    wrapped_lines,
};

/// What the card should offer as its fix.
enum CauseFix {
    Disable { hash: String, name: String },
    Remedy(CrashRemedy),
}

pub(super) fn cause_title(id: CrashCauseId) -> String {
    match id {
        CrashCauseId::CorruptArchive => {
            t("oneclient.components.crash_dialog.cause.corrupt_archive.title").to_string()
        }
        CrashCauseId::BrokenConfig => {
            t("oneclient.components.crash_dialog.cause.broken_config.title").to_string()
        }
        CrashCauseId::BrokenResourcePack => {
            t("oneclient.components.crash_dialog.cause.broken_resource_pack.title").to_string()
        }
        CrashCauseId::OutOfMemory => {
            t("oneclient.components.crash_dialog.cause.out_of_memory.title").to_string()
        }
        CrashCauseId::UnsupportedJava => {
            t("oneclient.components.crash_dialog.cause.unsupported_java.title").to_string()
        }
        CrashCauseId::WrongJavaBitness => {
            t("oneclient.components.crash_dialog.cause.wrong_java_bitness.title").to_string()
        }
        CrashCauseId::ModLoadFailure => {
            t("oneclient.components.crash_dialog.cause.mod_load_failure.title").to_string()
        }
        CrashCauseId::ModIncompatibility => {
            t("oneclient.components.crash_dialog.cause.mod_incompatibility.title").to_string()
        }
        CrashCauseId::ModLinkage => {
            t("oneclient.components.crash_dialog.cause.mod_linkage.title").to_string()
        }
        CrashCauseId::GraphicsDriver => {
            t("oneclient.components.crash_dialog.cause.graphics_driver.title").to_string()
        }
        CrashCauseId::OutdatedGraphicsDriver => {
            t("oneclient.components.crash_dialog.cause.outdated_graphics_driver.title").to_string()
        }
        CrashCauseId::NativeCrash => {
            t("oneclient.components.crash_dialog.cause.native_crash.title").to_string()
        }
        CrashCauseId::ShutdownTimeout => {
            t("oneclient.components.crash_dialog.cause.shutdown_timeout.title").to_string()
        }
    }
}

fn cause_body(id: CrashCauseId) -> String {
    match id {
        CrashCauseId::CorruptArchive => {
            t("oneclient.components.crash_dialog.cause.corrupt_archive.body").to_string()
        }
        CrashCauseId::BrokenConfig => {
            t("oneclient.components.crash_dialog.cause.broken_config.body").to_string()
        }
        CrashCauseId::BrokenResourcePack => {
            t("oneclient.components.crash_dialog.cause.broken_resource_pack.body").to_string()
        }
        CrashCauseId::OutOfMemory => {
            t("oneclient.components.crash_dialog.cause.out_of_memory.body").to_string()
        }
        CrashCauseId::UnsupportedJava => {
            t("oneclient.components.crash_dialog.cause.unsupported_java.body").to_string()
        }
        CrashCauseId::WrongJavaBitness => {
            t("oneclient.components.crash_dialog.cause.wrong_java_bitness.body").to_string()
        }
        CrashCauseId::ModLoadFailure => {
            t("oneclient.components.crash_dialog.cause.mod_load_failure.body").to_string()
        }
        CrashCauseId::ModIncompatibility => {
            t("oneclient.components.crash_dialog.cause.mod_incompatibility.body").to_string()
        }
        CrashCauseId::ModLinkage => {
            t("oneclient.components.crash_dialog.cause.mod_linkage.body").to_string()
        }
        CrashCauseId::GraphicsDriver => {
            t("oneclient.components.crash_dialog.cause.graphics_driver.body").to_string()
        }
        CrashCauseId::OutdatedGraphicsDriver => {
            t("oneclient.components.crash_dialog.cause.outdated_graphics_driver.body").to_string()
        }
        CrashCauseId::NativeCrash => {
            t("oneclient.components.crash_dialog.cause.native_crash.body").to_string()
        }
        CrashCauseId::ShutdownTimeout => {
            t("oneclient.components.crash_dialog.cause.shutdown_timeout.body").to_string()
        }
    }
}

fn detail_label(id: CrashCauseId) -> &'static str {
    match id {
        CrashCauseId::CorruptArchive => t("oneclient.components.crash_dialog.cause.file"),
        CrashCauseId::BrokenConfig => t("oneclient.components.crash_dialog.cause.config_file"),
        CrashCauseId::BrokenResourcePack => {
            t("oneclient.components.crash_dialog.cause.resource_pack")
        }
        CrashCauseId::NativeCrash => t("oneclient.components.crash_dialog.cause.library"),
        _ => t("oneclient.components.crash_dialog.cause.detail"),
    }
}

#[derive(PartialEq)]
pub(super) struct CrashCauseCard {
    pub(super) cluster_id: i64,
    pub(super) cause_id: CrashCauseId,
    pub(super) detail: Option<String>,
    pub(super) game_dir: Option<String>,
    pub(super) mod_issues: Vec<CrashModIssue>,
    pub(super) remedy: Option<CrashRemedy>,
}

impl Component for CrashCauseCard {
    fn render(&self) -> impl IntoElement {
        let dispatch = use_dispatch();
        let cluster = use_cluster_mutation();
        let cluster_id = self.cluster_id;

        let mut card = card()
            .spacing(CARD_SPACING)
            .child(
                label()
                    .text(t("oneclient.components.crash_dialog.cause.title"))
                    .font_size(text_size(10.))
                    .font_weight(FontWeight::SEMI_BOLD)
                    .color(colors::brand()),
            )
            .child(
                label()
                    .text(cause_body(self.cause_id))
                    .font_size(text_size(12.))
                    .width(Size::fill())
                    .color(colors::fg_secondary()),
            );

        if let Some(detail) = &self.detail {
            card = card.child(
                rect()
                    .vertical()
                    .width(Size::fill())
                    .spacing(2.)
                    .child(
                        label()
                            .text(detail_label(self.cause_id))
                            .font_size(text_size(10.))
                            .max_lines(1)
                            .color(colors::fg_secondary()),
                    )
                    .child(
                        label()
                            .text(detail.clone())
                            .font_family(crate::theme::mono_font())
                            .font_size(text_size(12.))
                            .width(Size::fill())
                            .max_lines(1)
                            .text_overflow(TextOverflow::Ellipsis)
                            .color(colors::fg_primary()),
                    ),
            );
        }

        let fix = fix_for_from_parts(self.cause_id, &self.mod_issues, self.remedy);
        if let Some(fix) = fix {
            card = card.child(match fix {
                CauseFix::Disable { hash, name } => Button::new()
                    .primary()
                    .on_press(move |_| {
                        cluster.mutate(ClusterAction::SetArtifactEnabled {
                            cluster_id,
                            hash: hash.clone(),
                            enabled: false,
                        });
                        dispatch.dismiss_game_crash(cluster_id);
                    })
                    .child(Icon::new(IconType::Minus).size(14.))
                    .text(tf(
                        "oneclient.components.crash_dialog.remedy.disable_mod",
                        &[&name],
                    ))
                    .into_element(),
                CauseFix::Remedy(remedy) => {
                    remedy_button(remedy, cluster_id, self.game_dir.clone(), dispatch)
                        .into_element()
                }
            });
        }

        card.into_element()
    }
}

fn fix_for_from_parts(
    id: CrashCauseId,
    mod_issues: &[CrashModIssue],
    remedy: Option<CrashRemedy>,
) -> Option<CauseFix> {
    if matches!(
        id,
        CrashCauseId::ModLoadFailure | CrashCauseId::ModIncompatibility
    ) {
        let disable = mod_issues.iter().find_map(|issue| {
            issue
                .target
                .hash
                .as_ref()
                .map(|hash| (hash.clone(), issue.target.name.clone()))
        });

        if let Some((hash, name)) = disable {
            return Some(CauseFix::Disable { hash, name });
        }
    }

    remedy.map(CauseFix::Remedy)
}

pub(super) fn diagnosis_height(crash: &GameCrash) -> f32 {
    let Some(id) = crash.cause_id else {
        return 0.;
    };

    let mut height = CARD_PADDING * 2.
        + KIND_LABEL_H
        + CARD_SPACING
        + wrapped_lines(&cause_body(id)) * CAUSE_LINE_H;

    if crash.cause_detail.is_some() {
        height += CARD_SPACING + CAUSE_LINE_H;
    }

    if fix_for_from_parts(id, &crash.mod_issues, crash.remedy).is_some() {
        height += CARD_SPACING + ACTIONS_H;
    }

    height
}
