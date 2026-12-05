//! Human-readable Transfer Center and 320px floating transfer popup.
//!
//! Translates internal transfer engine details into plain language so users
//! see filenames, sizes, throughput, ETA, and clear recovery actions.

use std::path::Path;

use iced::widget::{
    Space, button, column, container, progress_bar, row, scrollable, text, tooltip,
};
use iced::{Center, Element, Fill, Length, window};
use mountmate_core::process::MountStatus;
use mountmate_core::transfer::TransferSnapshot;

use super::components::{hairline, top_bar};
use super::svg_icons::{Icon, IconTone, icon};
use super::theme::{self, ProgressTone};
use crate::i18n::{Locale, TextKey};
use crate::mount_feedback::transfer_is_active;
use crate::transfer_center::{
    connection_view as transfer_connection_view, totals as transfer_totals,
};
use crate::{App, Message, format_bytes, popup_transfer_summary};

/// Plain-language per-mount high-speed transfer summary (no internal engine jargon).
pub(crate) fn human_transfer_summary(locale: Locale, snapshot: &TransferSnapshot) -> String {
    if snapshot.out_of_space {
        match locale {
            Locale::English => "Local cache space is full".into(),
            Locale::Chinese => "本地缓存空间不足".into(),
        }
    } else if snapshot.errors > 0 {
        match locale {
            Locale::English => format!("{} transfer issue(s)", snapshot.errors),
            Locale::Chinese => format!("{} 个文件直传失败", snapshot.errors),
        }
    } else if snapshot.uploading > 0 {
        if snapshot.files.is_empty() {
            match locale {
                Locale::English => format!("Direct transfer · {} file(s)…", snapshot.uploading),
                Locale::Chinese => format!("高速直传 · {} 个文件…", snapshot.uploading),
            }
        } else {
            match locale {
                Locale::English => format!(
                    "Direct transfer · {} file(s) · {:.0}%",
                    snapshot.uploading, snapshot.percentage
                ),
                Locale::Chinese => format!(
                    "高速直传 · {} 个文件 · {:.0}%",
                    snapshot.uploading, snapshot.percentage
                ),
            }
        }
    } else if snapshot.queued > 0 {
        match locale {
            Locale::English => format!(
                "{} file(s) waiting to transfer · {}",
                snapshot.queued,
                format_bytes(snapshot.queued_bytes)
            ),
            Locale::Chinese => format!(
                "{} 个文件等待直传 · {}",
                snapshot.queued,
                format_bytes(snapshot.queued_bytes)
            ),
        }
    } else if snapshot.synced {
        locale.text(TextKey::CloudSynced).into()
    } else {
        locale.text(TextKey::CheckingCloudState).into()
    }
}

pub(crate) fn center_view(app: &App) -> Element<'_, Message> {
    let locale = app.locale();
    let mounted: Vec<_> = app
        .mount_targets
        .iter()
        .filter(|server| app.mount_status(&server.id) == Some(MountStatus::Mounted))
        .collect();
    let has_mounted = !mounted.is_empty();
    let unavailable = mounted
        .iter()
        .filter(|server| app.mount_feedback.transfer_error(&server.id).is_some())
        .count();
    let totals = transfer_totals(
        mounted
            .iter()
            .map(|server| app.mount_feedback.snapshot(&server.id)),
    );

    let summary = if mounted.is_empty() {
        locale.text(TextKey::NoMountedConnections).to_owned()
    } else if totals.out_of_space {
        match locale {
            Locale::English => {
                "Local cache is full. Free disk space to resume direct transfers.".into()
            }
            Locale::Chinese => "本地缓存空间不足，请清理磁盘空间后继续直传。".into(),
        }
    } else if totals.errors > 0 {
        match locale {
            Locale::English => format!(
                "{} file(s) need attention across {} mounted target(s)",
                totals.errors,
                mounted.len()
            ),
            Locale::Chinese => format!(
                "{} 个文件直传异常，涉及 {} 个已挂载目录",
                totals.errors,
                mounted.len()
            ),
        }
    } else if unavailable > 0 && totals.pending_files > 0 {
        match locale {
            Locale::English => format!(
                "Direct transfer · {} file(s) · status unavailable for {} target(s)",
                totals.pending_files, unavailable
            ),
            Locale::Chinese => format!(
                "高速直传 · {} 个文件 · {} 个挂载目录暂无法读取状态",
                totals.pending_files, unavailable
            ),
        }
    } else if unavailable > 0 {
        match locale {
            Locale::English => format!("Transfer status unavailable for {unavailable} target(s)"),
            Locale::Chinese => format!("{unavailable} 个挂载目录暂无法读取直传状态"),
        }
    } else if totals.pending_files > 0 && totals.progress_available {
        match locale {
            Locale::English => format!(
                "Direct transfer · {} file(s) · {} of {}",
                totals.pending_files,
                format_bytes(totals.transferred_bytes),
                format_bytes(totals.total_bytes)
            ),
            Locale::Chinese => format!(
                "高速直传 · {} 个文件 · 已传输 {} / {}",
                totals.pending_files,
                format_bytes(totals.transferred_bytes),
                format_bytes(totals.total_bytes)
            ),
        }
    } else if totals.pending_files > 0 {
        match locale {
            Locale::English => format!(
                "Direct transfer · {} file(s) in progress…",
                totals.pending_files
            ),
            Locale::Chinese => format!("高速直传 · 正在后台传输 {} 个文件…", totals.pending_files),
        }
    } else if totals.unknown_connections > unavailable {
        match locale {
            Locale::English => format!(
                "Checking {} mounted target(s)…",
                totals.unknown_connections - unavailable
            ),
            Locale::Chinese => format!(
                "正在检查 {} 个已挂载目录…",
                totals.unknown_connections - unavailable
            ),
        }
    } else {
        locale.text(TextKey::AllCloudSynced).to_owned()
    };

    let header = top_bar(
        row![
            button(
                row![
                    icon(Icon::ChevronLeft, 15.0, IconTone::Secondary),
                    text(locale.text(TextKey::Back))
                        .size(13)
                        .font(theme::font_medium()),
                ]
                .spacing(4)
                .align_y(Center),
            )
            .padding([5, 10])
            .style(theme::button_ghost)
            .on_press(Message::CloseTransfers),
            text(locale.text(TextKey::TransferCenter))
                .size(16)
                .font(theme::font_semibold()),
        ]
        .spacing(8)
        .align_y(Center),
        tooltip(
            button(icon(Icon::Refresh, 15.0, IconTone::Secondary))
                .padding([7, 8])
                .style(theme::button_ghost)
                .on_press(Message::TransferTick),
            container(text(locale.text(TextKey::RefreshNow)).size(12))
                .padding([6, 8])
                .style(theme::tooltip_card),
            tooltip::Position::Bottom,
        ),
    );

    let overall_tone = if totals.errors > 0 || totals.out_of_space {
        ProgressTone::Danger
    } else {
        ProgressTone::Normal
    };
    let mut overview_col = column![
        row![
            icon(
                if totals.errors > 0 || totals.out_of_space {
                    Icon::Alert
                } else if totals.pending_files > 0 {
                    Icon::DirectTransfer
                } else {
                    Icon::Check
                },
                18.0,
                if totals.errors > 0 || totals.out_of_space {
                    IconTone::Danger
                } else if totals.pending_files > 0 {
                    IconTone::Accent
                } else {
                    IconTone::Success
                },
            ),
            text(summary).size(15).font(theme::font_semibold()),
        ]
        .spacing(8)
        .align_y(Center),
    ]
    .spacing(8);

    if totals.pending_files > 0 || totals.errors > 0 || totals.out_of_space {
        overview_col = overview_col
            .push(
                progress_bar(0.0..=100.0, totals.percentage as f32)
                    .girth(Length::Fixed(3.0))
                    .style(move |t| theme::progress_thin(t, overall_tone)),
            )
            .push(
                text(match locale {
                    Locale::English => format!(
                        "{} transferring · {} queued · {} failed",
                        totals.uploading, totals.queued, totals.errors
                    ),
                    Locale::Chinese => format!(
                        "直传中 {} · 排队 {} · 异常 {}",
                        totals.uploading, totals.queued, totals.errors
                    ),
                })
                .size(12)
                .style(theme::text_secondary),
            );
    }

    let overview_card = container(overview_col)
        .padding([14, 16])
        .width(Fill)
        .style(theme::card);

    let mut connections = column![].spacing(10).width(Fill);
    for server in mounted {
        connections = connections.push(transfer_connection_view(
            server,
            app.mount_feedback.snapshot(&server.id),
            app.mount_feedback.transfer_error(&server.id),
            locale,
        ));
    }
    if !has_mounted {
        connections = connections.push(
            container(
                column![
                    icon(Icon::DirectTransfer, 28.0, IconTone::Muted),
                    text(locale.text(TextKey::MountConnectionForTransfers))
                        .size(14)
                        .style(theme::text_secondary),
                ]
                .spacing(10)
                .align_x(Center),
            )
            .padding(44)
            .width(Fill)
            .center_x(Fill),
        );
    }

    container(
        column![
            header,
            container(
                column![overview_card, scrollable(connections).height(Fill)]
                    .spacing(14)
                    .width(Fill)
                    .height(Fill),
            )
            .padding([16, 20])
            .width(Fill)
            .height(Fill),
        ]
        .width(Fill)
        .height(Fill),
    )
    .width(Fill)
    .height(Fill)
    .style(theme::canvas)
    .into()
}

pub(crate) fn popup_view(app: &App, window: window::Id) -> Element<'_, Message> {
    let locale = app.locale();
    if app.transfer_popup != Some(window) {
        return container(
            row![
                icon(Icon::Check, 16.0, IconTone::Success),
                text(locale.text(TextKey::TransferCompleted))
                    .size(14)
                    .font(theme::font_medium()),
            ]
            .spacing(8)
            .align_y(Center),
        )
        .padding(16)
        .width(Fill)
        .height(Fill)
        .style(theme::canvas)
        .into();
    }

    let active: Vec<_> = app
        .mount_targets
        .iter()
        .filter(|server| {
            app.mount_status(&server.id) == Some(MountStatus::Mounted)
                && app
                    .mount_feedback
                    .snapshot(&server.id)
                    .is_some_and(transfer_is_active)
        })
        .collect();
    let totals = transfer_totals(
        active
            .iter()
            .map(|server| app.mount_feedback.snapshot(&server.id)),
    );
    let summary = if totals.out_of_space {
        match locale {
            Locale::English => "Local cache space is full".into(),
            Locale::Chinese => "本地缓存空间不足".into(),
        }
    } else {
        popup_transfer_summary(locale, &totals, active.len())
    };

    let current_file = active
        .iter()
        .find_map(|server| {
            app.mount_feedback
                .snapshot(&server.id)
                .and_then(|snapshot| {
                    snapshot
                        .files
                        .iter()
                        .find(|file| file.uploading)
                        .map(|file| {
                            let filename = Path::new(&file.name)
                                .file_name()
                                .unwrap_or_default()
                                .to_string_lossy();
                            format!(
                                "{} · {}/s",
                                filename,
                                format_bytes(file.speed.max(0.0) as u64)
                            )
                        })
                })
        })
        .unwrap_or_else(|| {
            if active.iter().any(|server| {
                app.mount_feedback
                    .snapshot(&server.id)
                    .is_some_and(|snapshot| snapshot.queued > 0 && snapshot.uploading == 0)
            }) {
                match locale {
                    Locale::English => "Waiting to transfer…".into(),
                    Locale::Chinese => "等待直传…".into(),
                }
            } else {
                locale.text(TextKey::WaitingRemoteConfirmation).into()
            }
        });

    let tone = if totals.errors > 0 || totals.out_of_space {
        ProgressTone::Danger
    } else {
        ProgressTone::Normal
    };

    let header = row![
        icon(
            Icon::DirectTransfer,
            16.0,
            if tone == ProgressTone::Danger {
                IconTone::Danger
            } else {
                IconTone::Accent
            },
        ),
        text(locale.text(TextKey::FileTransfer))
            .size(14)
            .font(theme::font_semibold()),
        Space::new().width(Fill),
        button(
            row![
                text(if app.transfer_popup_expanded {
                    locale.text(TextKey::HideDetails)
                } else {
                    locale.text(TextKey::ShowDetails)
                })
                .size(12),
                icon(
                    if app.transfer_popup_expanded {
                        Icon::ChevronUp
                    } else {
                        Icon::ChevronDown
                    },
                    13.0,
                    IconTone::Secondary,
                ),
            ]
            .spacing(4)
            .align_y(Center),
        )
        .padding([4, 8])
        .style(theme::button_ghost)
        .on_press(Message::TogglePopupDetails),
        button(icon(Icon::Close, 14.0, IconTone::Secondary))
            .padding([5, 6])
            .style(theme::button_ghost)
            .on_press(Message::ClosePopup(window)),
    ]
    .spacing(6)
    .align_y(Center);

    let mut content = column![
        header,
        text(summary).size(13).font(theme::font_medium()),
        progress_bar(0.0..=100.0, totals.percentage as f32)
            .girth(Length::Fixed(3.0))
            .style(move |t| theme::progress_thin(t, tone)),
        text(current_file).size(12).style(theme::text_secondary),
    ]
    .spacing(8);

    if app.transfer_popup_expanded {
        let mut details = column![].spacing(8);
        for server in active {
            details = details.push(transfer_connection_view(
                server,
                app.mount_feedback.snapshot(&server.id),
                app.mount_feedback.transfer_error(&server.id),
                locale,
            ));
        }
        content = content
            .push(hairline())
            .push(scrollable(details).height(Fill));
    }

    container(content)
        .padding(14)
        .width(Fill)
        .height(Fill)
        .style(theme::canvas)
        .into()
}
