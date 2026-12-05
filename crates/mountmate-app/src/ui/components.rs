//! Shared Apple-grade layout and feedback primitives.

use iced::widget::{Space, button, column, container, progress_bar, row, rule, text, tooltip};
use iced::{Border, Center, Color, Element, Fill, Length, Theme};
use mountmate_core::capacity::{CapacityInfo, CapacitySource, InodeInfo};
use mountmate_core::connection::ConnectionSource;

use super::UiMessage;
use super::svg_icons::{Icon, IconTone, icon};
use super::theme::{self, ProgressTone, tokens};
use crate::i18n::{Locale, TextKey};
use crate::transfer_center::TransferTotals;
use crate::{
    Message, capacity_soft_limit_help, format_bytes, inode_soft_limit_help, quota_usage_percent,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum StatusTone {
    Connected,
    Busy,
    Idle,
    Error,
}

pub(crate) fn status_dot<'a, M: 'a>(tone: StatusTone) -> Element<'a, M> {
    container(Space::new().width(8).height(8))
        .style(move |theme: &Theme| {
            let t = tokens(theme);
            let color = match tone {
                StatusTone::Connected => t.success,
                StatusTone::Busy => t.warning,
                StatusTone::Idle => t.ink_muted,
                StatusTone::Error => t.danger,
            };
            container::Style::default()
                .background(color)
                .border(Border {
                    color: Color::TRANSPARENT,
                    width: 0.0,
                    radius: 999.0.into(),
                })
        })
        .into()
}

pub(crate) fn hairline<'a, M: 'a>() -> Element<'a, M> {
    rule::horizontal(1).style(theme::hairline_rule).into()
}

pub(crate) fn vertical_hairline<'a, M: 'a>() -> Element<'a, M> {
    rule::vertical(1).style(theme::hairline_rule).into()
}

/// Minimal 52px single-row header bar with subtle hairline divider.
pub(crate) fn top_bar<'a>(
    left: impl Into<Element<'a, Message>>,
    right: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    column![
        container(
            row![left.into(), Space::new().width(Fill), right.into()]
                .spacing(12)
                .align_y(Center),
        )
        .padding([0, 20])
        .width(Fill)
        .height(Length::Fixed(52.0))
        .center_y(Length::Fixed(52.0))
        .style(theme::top_bar),
        hairline(),
    ]
    .width(Fill)
    .into()
}

/// Compact 3px slim capacity bar + single-line metadata.
///
/// Quota disclaimers and soft-limit details are tucked into a small hover info
/// icon instead of repeating a full sentence under every mounted drive.
pub(crate) fn capacity_strip<'a>(
    mountpoint_prefix: Option<String>,
    capacity: Option<&CapacityInfo>,
    checking: bool,
    locale: Locale,
) -> Element<'a, Message> {
    let mut parts = Vec::new();
    if let Some(prefix) = mountpoint_prefix
        && !prefix.is_empty()
    {
        parts.push(prefix);
    }

    let (percentage, usage_label, info_tip) = if let Some(cap) = capacity {
        let pct = quota_usage_percent(cap.used, cap.total);
        let label = match locale {
            Locale::English => format!(
                "{} / {} ({}%)",
                format_bytes(cap.used),
                format_bytes(cap.total),
                cap.percent
            ),
            Locale::Chinese => format!(
                "已用 {} / {}（{}%）",
                format_bytes(cap.used),
                format_bytes(cap.total),
                cap.percent
            ),
        };
        let mut tips = Vec::new();
        if let Some(soft) = capacity_soft_limit_help(Some(cap), locale) {
            tips.push(soft);
        }
        if cap.source == CapacitySource::LustreProjectQuota {
            tips.push(
                match locale {
                    Locale::English => {
                        "Quota snapshot; the server decides whether writes are allowed."
                    }
                    Locale::Chinese => "配额快照仅供参考，能否写入由服务器判定。",
                }
                .to_owned(),
            );
        }
        let tip = (!tips.is_empty()).then(|| tips.join("\n"));
        (Some(pct), label, tip)
    } else if checking {
        (
            None,
            match locale {
                Locale::English => "Checking space…".into(),
                Locale::Chinese => "正在查询容量…".into(),
            },
            None,
        )
    } else {
        (None, String::new(), None)
    };

    if !usage_label.is_empty() {
        parts.push(usage_label);
    }

    let mut summary_row = row![
        text(parts.join("  ·  "))
            .size(12)
            .style(theme::text_secondary)
    ]
    .spacing(6)
    .align_y(Center);

    if let Some(tip) = info_tip {
        summary_row = summary_row.push(tooltip(
            container(icon(Icon::Info, 13.0, IconTone::Muted)).padding([1, 2]),
            container(text(tip).size(12))
                .padding([8, 10])
                .max_width(280)
                .style(theme::tooltip_card),
            tooltip::Position::Top,
        ));
    }

    let mut content = column![summary_row].spacing(5).width(Fill);
    if let Some(pct) = percentage {
        let tone =
            progress_tone_for_percent(pct, capacity.is_some_and(CapacityInfo::soft_limit_exceeded));
        content = content.push(
            progress_bar(0.0..=100.0, pct)
                .girth(Length::Fixed(3.0))
                .style(move |theme| theme::progress_thin(theme, tone)),
        );
    }
    if let Some(inode) = capacity.and_then(|cap| cap.inode.as_ref())
        && (inode.percent >= 80 || inode.soft_limit_exceeded())
    {
        content = content.push(inode_warning_strip(inode, locale));
    }
    content.into()
}

fn inode_warning_strip<'a>(inode: &InodeInfo, locale: Locale) -> Element<'a, Message> {
    let pct = quota_usage_percent(inode.used, inode.total);
    let tone = progress_tone_for_percent(pct, inode.soft_limit_exceeded());
    let label = match locale {
        Locale::English => format!(
            "File count: {} / {} ({}%)",
            inode.used, inode.total, inode.percent
        ),
        Locale::Chinese => format!(
            "文件数配额：{} / {}（{}%）",
            inode.used, inode.total, inode.percent
        ),
    };
    let mut header = row![
        icon(
            Icon::Alert,
            12.0,
            if tone == ProgressTone::Danger {
                IconTone::Danger
            } else {
                IconTone::Warning
            },
        ),
        text(label).size(11).style(if tone == ProgressTone::Danger {
            theme::text_danger
        } else {
            theme::text_secondary
        }),
    ]
    .spacing(5)
    .align_y(Center);
    if let Some(tip) = inode_soft_limit_help(inode, locale) {
        header = header.push(tooltip(
            container(icon(Icon::Info, 12.0, IconTone::Muted)).padding([0, 2]),
            container(text(tip).size(12))
                .padding([8, 10])
                .max_width(260)
                .style(theme::tooltip_card),
            tooltip::Position::Top,
        ));
    }
    column![
        header,
        progress_bar(0.0..=100.0, pct)
            .girth(Length::Fixed(3.0))
            .style(move |theme| theme::progress_thin(theme, tone)),
    ]
    .spacing(4)
    .width(Fill)
    .into()
}

pub(crate) fn progress_tone_for_percent(percent: f32, soft_exceeded: bool) -> ProgressTone {
    if percent >= 95.0 {
        ProgressTone::Danger
    } else if percent >= 80.0 || soft_exceeded {
        ProgressTone::Warning
    } else {
        ProgressTone::Normal
    }
}

/// Floating 44px bottom transfer capsule. Rendered only while transfers are active.
pub(crate) fn transfer_capsule<'a>(
    totals: &TransferTotals,
    speed_bytes_per_sec: u64,
    locale: Locale,
) -> Element<'a, Message> {
    let tone = if totals.errors > 0 || totals.out_of_space {
        ProgressTone::Danger
    } else {
        ProgressTone::Normal
    };
    let pending_count = totals.pending_files.max(1);
    let status_text = if totals.out_of_space {
        match locale {
            Locale::English => "Transfer paused · Local cache full".into(),
            Locale::Chinese => "直传暂停 · 本地缓存空间不足".into(),
        }
    } else if totals.errors > 0 {
        match locale {
            Locale::English => format!("Transfer issue · {} file(s) failed", totals.errors),
            Locale::Chinese => format!("直传异常 · {} 个文件未完成", totals.errors),
        }
    } else if speed_bytes_per_sec > 0 {
        match locale {
            Locale::English => format!(
                "Direct transfer · {pending_count} file(s) · {}/s",
                format_bytes(speed_bytes_per_sec)
            ),
            Locale::Chinese => format!(
                "高速直传 · {pending_count} 个文件 · {}/s",
                format_bytes(speed_bytes_per_sec)
            ),
        }
    } else {
        match locale {
            Locale::English => format!("Direct transfer · {pending_count} file(s)"),
            Locale::Chinese => format!("高速直传 · {pending_count} 个文件"),
        }
    };

    let progress = progress_bar(0.0..=100.0, totals.percentage as f32)
        .girth(Length::Fixed(3.0))
        .length(Length::Fixed(110.0))
        .style(move |theme| theme::progress_thin(theme, tone));

    let expand_label = match locale {
        Locale::English => "Expand",
        Locale::Chinese => "展开",
    };

    let icon_tone = if tone == ProgressTone::Danger {
        IconTone::Danger
    } else {
        IconTone::Accent
    };

    container(
        row![
            icon(Icon::DirectTransfer, 16.0, icon_tone),
            text(status_text).size(13).font(theme::font_medium()),
            Space::new().width(Fill),
            progress,
            button(
                row![
                    text(expand_label).size(12).font(theme::font_medium()),
                    icon(Icon::ChevronRight, 13.0, IconTone::Secondary),
                ]
                .spacing(4)
                .align_y(Center),
            )
            .padding([5, 10])
            .style(theme::button_secondary)
            .on_press(Message::OpenTransfers),
        ]
        .spacing(12)
        .align_y(Center),
    )
    .padding([0, 14])
    .width(Fill)
    .height(Length::Fixed(44.0))
    .center_y(Length::Fixed(44.0))
    .style(theme::transfer_capsule)
    .into()
}

/// First-run empty state with direct scenario entry points.
pub(crate) fn empty_state<'a>(locale: Locale, can_add: bool) -> Element<'a, Message> {
    let headline = match locale {
        Locale::English => "Turn HPC parallel storage and remote servers into fast local drives",
        Locale::Chinese => "把超算并行存储和远程服务器，直接变成你的本地高速磁盘",
    };
    let subtitle = match locale {
        Locale::English => {
            "Direct compute-node parallel storage with fast local read and write for large datasets."
        }
        Locale::Chinese => "直连计算节点并行存储，海量数据与算例本地直读直写。",
    };
    let empty_note = locale.text(TextKey::NoSavedConnections);
    let storage_cta = match locale {
        Locale::English => "Connect HPC Storage (One-Click)",
        Locale::Chinese => "连接超算高速存储（一键登录）",
    };
    let custom_cta = match locale {
        Locale::English => "Add Custom SSH Server",
        Locale::Chinese => "添加自定义 SSH 服务器",
    };
    let import_cta = match locale {
        Locale::English => "Import from ~/.ssh/config",
        Locale::Chinese => "从 ~/.ssh/config 导入",
    };

    let emblem = container(icon(Icon::StorageArray, 34.0, IconTone::Accent))
        .width(Length::Fixed(64.0))
        .height(Length::Fixed(64.0))
        .center_x(Length::Fixed(64.0))
        .center_y(Length::Fixed(64.0))
        .style(theme::accent_badge);

    container(
        column![
            emblem,
            Space::new().height(6),
            text(headline).size(20).font(theme::font_semibold()),
            text(subtitle).size(13).style(theme::text_secondary),
            text(empty_note).size(12).style(theme::text_muted),
            Space::new().height(10),
            row![
                button(
                    row![
                        icon(
                            Icon::StorageArray,
                            16.0,
                            if can_add {
                                IconTone::OnAccent
                            } else {
                                IconTone::Disabled
                            },
                        ),
                        text(storage_cta).size(13).font(theme::font_medium()),
                    ]
                    .spacing(8)
                    .align_y(Center),
                )
                .padding([10, 18])
                .style(theme::button_primary)
                .on_press_maybe(can_add.then_some(Message::Ui(
                    UiMessage::AddConnectionWithSource(ConnectionSource::SaiCluster)
                ))),
                button(
                    row![
                        icon(
                            Icon::Plus,
                            15.0,
                            if can_add {
                                IconTone::Primary
                            } else {
                                IconTone::Disabled
                            },
                        ),
                        text(custom_cta).size(13).font(theme::font_medium()),
                    ]
                    .spacing(7)
                    .align_y(Center),
                )
                .padding([10, 16])
                .style(theme::button_secondary)
                .on_press_maybe(can_add.then_some(Message::Ui(
                    UiMessage::AddConnectionWithSource(ConnectionSource::Manual)
                ))),
            ]
            .spacing(12)
            .align_y(Center),
            button(
                row![
                    icon(
                        Icon::Import,
                        14.0,
                        if can_add {
                            IconTone::Secondary
                        } else {
                            IconTone::Disabled
                        },
                    ),
                    text(import_cta).size(13),
                ]
                .spacing(6)
                .align_y(Center),
            )
            .padding([6, 12])
            .style(theme::button_ghost)
            .on_press_maybe(can_add.then_some(Message::Ui(
                UiMessage::AddConnectionWithSource(ConnectionSource::SshConfigBatch)
            ))),
        ]
        .spacing(10)
        .align_x(Center)
        .max_width(580),
    )
    .padding([48, 24])
    .width(Fill)
    .center_x(Fill)
    .into()
}
