//! Embedded monochrome 1.5px-stroke SVG icon set.
//!
//! Uses explicit black strokes inside each inline SVG so `iced::widget::svg`
//! tinting (`svg::Style { color: Some(...) }`) cleanly recolors icons to match
//! both light and dark themes with zero external asset I/O.

use iced::widget::svg;
use iced::{Color, ContentFit, Element, Length, Theme};

use super::theme::tokens;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Icon {
    CloudDrive,
    ServerStack,
    FolderOpen,
    Eject,
    Plus,
    MoreHorizontal,
    Search,
    Refresh,
    Settings,
    UploadCloud,
    Terminal,
    Info,
    Close,
    ChevronUp,
    ChevronDown,
    ChevronLeft,
    ChevronRight,
    Trash,
    Edit,
    Document,
    Check,
    Alert,
    Tag,
    Sliders,
    Palette,
    HardDrive,
    Shield,
    Import,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum IconTone {
    Primary,
    Secondary,
    Muted,
    Accent,
    OnAccent,
    Danger,
    Success,
    Warning,
}

impl Icon {
    const fn svg_bytes(self) -> &'static [u8] {
        match self {
            Self::CloudDrive => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="##000000" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><path d="M5.5 14.5h9.2a3.3 3.3 0 0 0 .5-6.56A4.8 4.8 0 0 0 6 6.7a3.6 3.6 0 0 0-.5 7.8Z"/><path d="M4.5 17h11"/></svg>"##,
            Self::ServerStack => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="##000000" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="3.5" width="14" height="5" rx="1.5"/><rect x="3" y="11.5" width="14" height="5" rx="1.5"/><path d="M6 6h.01M6 14h.01"/></svg>"##,
            Self::FolderOpen => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="##000000" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><path d="M3 6.5A1.5 1.5 0 0 1 4.5 5h3.3l1.7 1.7h6A1.5 1.5 0 0 1 17 8.2v6.3A1.5 1.5 0 0 1 15.5 16h-11A1.5 1.5 0 0 1 3 14.5v-8Z"/></svg>"##,
            Self::Eject => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="##000000" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><path d="M10 4.5 4.8 11h10.4L10 4.5Z"/><path d="M4.8 14.5h10.4"/></svg>"##,
            Self::Plus => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="##000000" stroke-width="1.6" stroke-linecap="round"><path d="M10 4.2v11.6M4.2 10h11.6"/></svg>"##,
            Self::MoreHorizontal => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="##000000"><circle cx="4.5" cy="10" r="1.35"/><circle cx="10" cy="10" r="1.35"/><circle cx="15.5" cy="10" r="1.35"/></svg>"##,
            Self::Search => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="##000000" stroke-width="1.5" stroke-linecap="round"><circle cx="8.8" cy="8.8" r="5.3"/><path d="m13 13 3.6 3.6"/></svg>"##,
            Self::Refresh => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="##000000" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><path d="M16.2 10a6.2 6.2 0 1 1-1.6-4.2"/><path d="M16.2 3.8v3.1h-3.1"/></svg>"##,
            Self::Settings => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="##000000" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><circle cx="10" cy="10" r="2.6"/><path d="M10 3.2v1.6M10 15.2v1.6M3.2 10h1.6M15.2 10h1.6M5.2 5.2l1.1 1.1M13.7 13.7l1.1 1.1M14.8 5.2l-1.1 1.1M6.3 13.7l-1.1 1.1"/></svg>"##,
            Self::UploadCloud => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="##000000" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><path d="M6.5 14.5H5.2a3.2 3.2 0 0 1-.4-6.37A4.6 4.6 0 0 1 13.8 7a3.2 3.2 0 0 1 1.2 6.2"/><path d="M10 16.5v-6m0 0-2.2 2.2M10 10.5l2.2 2.2"/></svg>"##,
            Self::Terminal => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="##000000" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><rect x="2.8" y="4" width="14.4" height="12" rx="2"/><path d="m6.2 8 2.4 2-2.4 2M10.5 12.2h3.2"/></svg>"##,
            Self::Info => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="##000000" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><circle cx="10" cy="10" r="6.8"/><path d="M10 9.2v4.1M10 6.7h.01"/></svg>"##,
            Self::Close => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="##000000" stroke-width="1.6" stroke-linecap="round"><path d="m5.5 5.5 9 9m0-9-9 9"/></svg>"##,
            Self::ChevronUp => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="##000000" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><path d="m5.5 12.2 4.5-4.4 4.5 4.4"/></svg>"##,
            Self::ChevronDown => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="##000000" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><path d="m5.5 7.8 4.5 4.4 4.5-4.4"/></svg>"##,
            Self::ChevronLeft => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="##000000" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><path d="m12.2 5.5-4.4 4.5 4.4 4.5"/></svg>"##,
            Self::ChevronRight => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="##000000" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><path d="m7.8 5.5 4.4 4.5-4.4 4.5"/></svg>"##,
            Self::Trash => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="##000000" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><path d="M4.2 6h11.6M7.5 6V4.5A1.2 1.2 0 0 1 8.7 3.3h2.6a1.2 1.2 0 0 1 1.2 1.2V6m-6.7 0 .7 9.4a1.5 1.5 0 0 0 1.5 1.4h4a1.5 1.5 0 0 0 1.5-1.4L14.2 6"/></svg>"##,
            Self::Edit => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="##000000" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><path d="M13.5 3.8a1.9 1.9 0 0 1 2.7 2.7l-8.4 8.4-3.6.9.9-3.6 8.4-8.4Z"/></svg>"##,
            Self::Document => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="##000000" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><path d="M5.5 3.2h6.2l3.3 3.3v10.3a1.2 1.2 0 0 1-1.2 1.2H5.5a1.2 1.2 0 0 1-1.2-1.2V4.4a1.2 1.2 0 0 1 1.2-1.2Z"/><path d="M7.3 10h5.4M7.3 13.2h3.6"/></svg>"##,
            Self::Check => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="##000000" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="m4.5 10.4 3.6 3.6 7.4-7.8"/></svg>"##,
            Self::Alert => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="##000000" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><path d="M10 3.3 2.8 15.8h14.4L10 3.3Z"/><path d="M10 8.2v3.6M10 14h.01"/></svg>"##,
            Self::Tag => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="##000000" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><path d="M3.5 10.2V4.5a1 1 0 0 1 1-1h5.7l6.3 6.3a1.4 1.4 0 0 1 0 2l-4.7 4.7a1.4 1.4 0 0 1-2 0l-6.3-6.3Z"/><circle cx="7.2" cy="7.2" r="1"/></svg>"##,
            Self::Sliders => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="##000000" stroke-width="1.5" stroke-linecap="round"><path d="M3.5 6h4M11.5 6h5M3.5 14h8M15.5 14h1"/><circle cx="9.5" cy="6" r="1.8"/><circle cx="13.5" cy="14" r="1.8"/></svg>"##,
            Self::Palette => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="##000000" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><path d="M10 3.2a6.8 6.8 0 1 0 0 13.6h1.2a1.6 1.6 0 0 0 1.2-2.6 1.4 1.4 0 0 1 1.1-2.3h1.3a2 2 0 0 0 2-2A6.8 6.8 0 0 0 10 3.2Z"/><circle cx="7" cy="8.5" r=".7" fill="##000000"/><circle cx="10" cy="6.8" r=".7" fill="##000000"/><circle cx="13" cy="8.5" r=".7" fill="##000000"/></svg>"##,
            Self::HardDrive => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="##000000" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><path d="M3.5 12h13v3.5a1.5 1.5 0 0 1-1.5 1.5H5a1.5 1.5 0 0 1-1.5-1.5V12Z"/><path d="M3.5 12 5.4 4.8A1.5 1.5 0 0 1 6.85 3.7h6.3a1.5 1.5 0 0 1 1.45 1.1L16.5 12"/><path d="M13.5 14.5h.01"/></svg>"##,
            Self::Shield => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="##000000" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><path d="M10 3 4.2 5.4v4.3c0 3.6 2.5 6.4 5.8 7.3 3.3-.9 5.8-3.7 5.8-7.3V5.4L10 3Z"/></svg>"##,
            Self::Import => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="##000000" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><path d="M10 3.5v8.8m0 0-2.8-2.8M10 12.3l2.8-2.8"/><path d="M3.8 13.5v2a1.5 1.5 0 0 0 1.5 1.5h9.4a1.5 1.5 0 0 0 1.5-1.5v-2"/></svg>"##,
        }
    }
}

fn tone_color(theme: &Theme, tone: IconTone) -> Color {
    let t = tokens(theme);
    match tone {
        IconTone::Primary => t.ink_primary,
        IconTone::Secondary => t.ink_secondary,
        IconTone::Muted => t.ink_muted,
        IconTone::Accent => t.accent,
        IconTone::OnAccent => t.accent_ink,
        IconTone::Danger => t.danger,
        IconTone::Success => t.success,
        IconTone::Warning => t.warning,
    }
}

pub(crate) fn icon<'a, M: 'a>(kind: Icon, size: f32, tone: IconTone) -> Element<'a, M> {
    svg(svg::Handle::from_memory(kind.svg_bytes()))
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .content_fit(ContentFit::Contain)
        .style(move |theme, _status| svg::Style {
            color: Some(tone_color(theme, tone)),
        })
        .into()
}
