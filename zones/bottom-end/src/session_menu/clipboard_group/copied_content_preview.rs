use std::path::Path;

use maud::{Markup, html};
use sottomano_surfaces::{
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    notification_toasts::{ongoing_toast::ToastActionButton, toast_body::definition_list},
};
use sottomano_system_readings::{
    desktop_notifications::notification_data::ActionButtonTone,
    desktop_windows_apps::clipboard_selection_watch::{
        CopiedSelection, copied_text_kind::CopiedTextKind,
    },
};
use sottomano_toml_config::clipboard_sharing::{ClipboardSharing, ShareCommandGlyph};

use super::current_clipboard::CurrentClipboardMessage;

pub(super) const PREVIEW_WIDTH_PX: f32 = 320.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum CopiedContentKind {
    Link,
    FilePath,
    Text,
    Image,
    OtherFormats,
    Secret,
}

impl CopiedContentKind {
    pub(super) fn glyph(self) -> IconGlyph {
        IconGlyph::from(match self {
            CopiedContentKind::Link => Phosphor::Link(Weight::Regular),
            CopiedContentKind::FilePath => Phosphor::File(Weight::Regular),
            CopiedContentKind::Text => Phosphor::TextAa(Weight::Regular),
            CopiedContentKind::Image => Phosphor::Image(Weight::Regular),
            CopiedContentKind::OtherFormats => Phosphor::Clipboard(Weight::Regular),
            CopiedContentKind::Secret => Phosphor::Lock(Weight::Regular),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct CopiedContentPreview {
    pub(super) kind: CopiedContentKind,
    pub(super) headline: String,
    pub(super) detail: String,
}

fn counted(count: usize, singular: &str, plural: &str) -> String {
    if count == 1 {
        format!("{count} {singular}")
    } else {
        format!("{count} {plural}")
    }
}

pub(super) fn copied_content_preview(copied: &CopiedSelection) -> CopiedContentPreview {
    match copied {
        CopiedSelection::Text { text, kind } => match kind {
            CopiedTextKind::Link(link) => CopiedContentPreview {
                kind: CopiedContentKind::Link,
                headline: link.host_str().unwrap_or_default().to_owned(),
                detail: link.path().to_owned(),
            },
            CopiedTextKind::FilePath(path) => CopiedContentPreview {
                kind: CopiedContentKind::FilePath,
                headline: path.file_name().map_or_else(
                    || path.display().to_string(),
                    |file_name| Path::new(file_name).display().to_string(),
                ),
                detail: path
                    .parent()
                    .map(|folder| folder.display().to_string())
                    .unwrap_or_default(),
            },
            CopiedTextKind::Plain => CopiedContentPreview {
                kind: CopiedContentKind::Text,
                headline: text.trim().lines().next().unwrap_or_default().to_owned(),
                detail: format!(
                    "{}, {}",
                    counted(text.trim().lines().count(), "line", "lines"),
                    counted(text.chars().count(), "character", "characters"),
                ),
            },
        },
        CopiedSelection::Image {
            mime_type,
            pixel_extent,
        } => CopiedContentPreview {
            kind: CopiedContentKind::Image,
            headline: mime_type.clone(),
            detail: format!("{} × {}", pixel_extent.width, pixel_extent.height),
        },
        CopiedSelection::Unpreviewed { mime_types } => CopiedContentPreview {
            kind: CopiedContentKind::OtherFormats,
            headline: mime_types.first().cloned().unwrap_or_default(),
            detail: counted(mime_types.len(), "format", "formats"),
        },
    }
}

pub(super) fn text_block(text: &str, sharing: &ClipboardSharing) -> Markup {
    let shown_lines: Vec<&str> = text.lines().take(sharing.toast_preview_lines).collect();
    let hidden_line_count = text.lines().count() - shown_lines.len();
    html! {
        pre { (shown_lines.join("\n")) }
        @if hidden_line_count > 0 {
            (counted(hidden_line_count, "more line", "more lines"))
        }
    }
}

fn typable(text: &str) -> bool {
    text.chars().all(|character| !character.is_control())
}

pub(super) fn type_actions(text: &str) -> Vec<ToastActionButton<CurrentClipboardMessage>> {
    if typable(text) {
        vec![plain_action(
            Phosphor::Keyboard(Weight::Regular),
            "Type",
            CurrentClipboardMessage::TypeCopiedText,
        )]
    } else {
        Vec::new()
    }
}

pub(super) fn copy_toast_body(copied: &CopiedSelection, sharing: &ClipboardSharing) -> Markup {
    match copied {
        CopiedSelection::Text { text, .. } => text_block(text, sharing),
        CopiedSelection::Image {
            mime_type,
            pixel_extent,
        } => definition_list([
            ("Format", mime_type.clone()),
            (
                "Size",
                format!("{} × {}", pixel_extent.width, pixel_extent.height),
            ),
        ]),
        CopiedSelection::Unpreviewed { mime_types } => html! {
            @for mime_type in mime_types.iter().take(sharing.toast_preview_lines) {
                (mime_type) "\n"
            }
        },
    }
}

fn share_command_glyph(glyph: ShareCommandGlyph) -> IconGlyph {
    IconGlyph::from(match glyph {
        ShareCommandGlyph::Note => Phosphor::Note(Weight::Regular),
        ShareCommandGlyph::Terminal => Phosphor::TerminalWindow(Weight::Regular),
        ShareCommandGlyph::Robot => Phosphor::Robot(Weight::Regular),
        ShareCommandGlyph::Chat => Phosphor::ChatCircle(Weight::Regular),
        ShareCommandGlyph::Envelope => Phosphor::Envelope(Weight::Regular),
        ShareCommandGlyph::Bookmark => Phosphor::BookmarkSimple(Weight::Regular),
        ShareCommandGlyph::Translate => Phosphor::Translate(Weight::Regular),
        ShareCommandGlyph::Code => Phosphor::Code(Weight::Regular),
        ShareCommandGlyph::Phone => Phosphor::DeviceMobile(Weight::Regular),
        ShareCommandGlyph::Cloud => Phosphor::Cloud(Weight::Regular),
    })
}

fn plain_action(
    phosphor: Phosphor,
    label: &str,
    on_button_pressed: CurrentClipboardMessage,
) -> ToastActionButton<CurrentClipboardMessage> {
    ToastActionButton {
        glyph: IconGlyph::from(phosphor),
        button_label: label.to_owned(),
        tone: ActionButtonTone::Plain,
        on_button_pressed,
    }
}

pub(super) fn copy_toast_actions(
    copied: &CopiedSelection,
    sharing: &ClipboardSharing,
) -> Vec<ToastActionButton<CurrentClipboardMessage>> {
    let CopiedSelection::Text { text, kind } = copied else {
        return Vec::new();
    };
    let content_action = match kind {
        CopiedTextKind::Link(link) => plain_action(
            Phosphor::ArrowSquareOut(Weight::Regular),
            "Open",
            CurrentClipboardMessage::Open(link.to_string()),
        ),
        CopiedTextKind::FilePath(path) => plain_action(
            Phosphor::ArrowSquareOut(Weight::Regular),
            "Open",
            CurrentClipboardMessage::Open(path.display().to_string()),
        ),
        CopiedTextKind::Plain => plain_action(
            Phosphor::MagnifyingGlass(Weight::Regular),
            "Search",
            CurrentClipboardMessage::Search(text.trim().to_owned()),
        ),
    };
    let share_actions = sharing
        .share_commands
        .iter()
        .map(|share_command| ToastActionButton {
            glyph: share_command_glyph(share_command.glyph),
            button_label: share_command.label.clone(),
            tone: ActionButtonTone::Plain,
            on_button_pressed: CurrentClipboardMessage::Share(share_command.command.clone()),
        });
    type_actions(text)
        .into_iter()
        .chain([content_action])
        .chain(share_actions)
        .collect()
}
