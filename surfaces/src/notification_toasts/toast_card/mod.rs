use corredo::theming::{pill_corners, thin_outline};
use sottomano_shell_themes::layer_appearance::LayerAppearance;

mod toast_card_actions;
pub mod toast_card_icons;

use std::time::SystemTime;

use chrono::{DateTime, Utc};
use corredo::changing_text::MarkupText;
use iced::{
    Alignment, Color, Element, Length, Shadow,
    theme::palette::{Extended, Pair},
    widget::{Column, Row, container, mouse_area, progress_bar, space},
};
use sottomano_system_readings::desktop_notifications::notification_data::{
    NotificationBody, NotificationProgress, NotifyingAppName, ReplyPrompt,
};
use sottomano_toml_config::{Config, severity::Severity};
use uom::si::{f64::Ratio, ratio::ratio};

use self::toast_card_icons::{CardImage, icon_slot, preview_widget};
use super::{Notification, toast_card_backdrop::ToastCardBackdrop, toast_lifecycle::ToastKind};
use crate::{
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::PointerPresence,
    icon_catalog::drawable_icon_catalog::IconCatalog,
    localized_text::localized_durations::relative_moment_text,
    notification_toasts::{
        toast_messages::{NotificationMessage, ToastActivationMessage, ToastLifecycleMessage},
        typing_under_cards::CardBackgroundFade,
    },
    shell_theme::themed_text::{panel_text, resolved_font_faces, resolved_text_face},
};

fn severity_color(palette: &Extended, severity: Severity) -> Color {
    match severity {
        Severity::Quiet => palette.secondary.base.color,
        Severity::Normal => palette.primary.base.color,
        Severity::Warning => palette.warning.base.color,
        Severity::Critical => palette.danger.base.color,
    }
}

pub const TOAST_CARD_WIDTH_PX: f32 = 440.0;
const TOAST_PREVIEW_MAX_HEIGHT_PX: f32 = 180.0;

pub struct ToastCard<'toast, Routed> {
    notif: &'toast Notification<Routed>,
    icon_catalog: &'toast IconCatalog,
    config: &'toast Config,
    extended_palette: Extended,
    notification_appearance: LayerAppearance,
    panel_appearance: LayerAppearance,
    now: SystemTime,
    reveal: f32,
    background_fade: CardBackgroundFade,
}

impl<'toast, Routed> ToastCard<'toast, Routed> {
    pub fn new(
        notif: &'toast Notification<Routed>,
        icon_catalog: &'toast IconCatalog,
        config: &'toast Config,
        extended_palette: Extended,
        notification_appearance: LayerAppearance,
        panel_appearance: LayerAppearance,
        now: SystemTime,
    ) -> Self {
        Self {
            notif,
            icon_catalog,
            config,
            extended_palette,
            notification_appearance,
            panel_appearance,
            now,
            reveal: 1.0,
            background_fade: CardBackgroundFade::Resting,
        }
    }

    #[must_use]
    pub fn background_fade(mut self, background_fade: CardBackgroundFade) -> Self {
        self.background_fade = background_fade;
        self
    }

    #[must_use]
    pub fn reveal(mut self, reveal: f32) -> Self {
        self.reveal = reveal;
        self
    }
}

impl<Routed> From<ToastCard<'_, Routed>> for Element<'_, NotificationMessage> {
    fn from(card: ToastCard<'_, Routed>) -> Self {
        let id = &card.notif.id;
        let style = card.style(PointerPresence::NotPointedAt);
        let text = style.text_color.unwrap_or_default();
        let mut body_row = Row::new()
            .spacing(card.config.theme.spacing.group_gap)
            .align_y(Alignment::Center);
        if let Some(icon) = icon_slot(
            &card.notif.icons,
            card.icon_catalog,
            card.config,
            card.reveal,
            text,
        ) {
            body_row = body_row.push(icon);
        }
        body_row = body_row.push(card.column(text));

        let framed_card = container(body_row)
            .width(Length::Fixed(TOAST_CARD_WIDTH_PX))
            .padding(card.config.theme.spacing.surface_inset)
            .style(move |_| container::Style {
                text_color: style.text_color,
                ..container::Style::default()
            });
        let backdropped_card = ToastCardBackdrop::new(
            framed_card,
            style,
            card.style(PointerPresence::PointedAt),
            card.background_fade,
        );

        mouse_area(backdropped_card)
            .on_enter(NotificationMessage::Lifecycle(
                ToastLifecycleMessage::HoverChanged {
                    id: id.clone(),
                    pointer_presence: PointerPresence::PointedAt,
                },
            ))
            .on_exit(NotificationMessage::Lifecycle(
                ToastLifecycleMessage::HoverChanged {
                    id: id.clone(),
                    pointer_presence: PointerPresence::NotPointedAt,
                },
            ))
            .on_press(NotificationMessage::Activation(
                ToastActivationMessage::BodyClicked(id.clone()),
            ))
            .on_right_press(NotificationMessage::Lifecycle(
                ToastLifecycleMessage::Dismiss(id.clone()),
            ))
            .into()
    }
}

impl<Routed> ToastCard<'_, Routed> {
    fn card_surface(&self, pointer_presence: PointerPresence) -> Pair {
        let background = self.extended_palette.background;
        match pointer_presence {
            PointerPresence::PointedAt => background.strong,
            PointerPresence::NotPointedAt => background.weak,
        }
    }

    fn outline_color(&self, pointer_presence: PointerPresence) -> Color {
        let palette = &self.extended_palette;
        match self.notif.data.severity {
            Severity::Critical => match pointer_presence {
                PointerPresence::PointedAt => palette.danger.strong.color,
                PointerPresence::NotPointedAt => palette.danger.base.color,
            },
            Severity::Quiet | Severity::Normal | Severity::Warning => match pointer_presence {
                PointerPresence::PointedAt => palette.background.stronger.color,
                PointerPresence::NotPointedAt => palette.background.strong.color,
            },
        }
    }

    fn style(&self, pointer_presence: PointerPresence) -> container::Style {
        let surface = self.card_surface(pointer_presence);
        let opacity = match pointer_presence {
            PointerPresence::PointedAt => 1.0,
            PointerPresence::NotPointedAt => self.notification_appearance.frame.opacity,
        };
        let shadow = self.notification_appearance.frame.lifted_drop_shadow();
        container::Style::default()
            .background(surface.color.scale_alpha(opacity * self.reveal))
            .border(
                thin_outline(
                    self.outline_color(pointer_presence)
                        .scale_alpha(self.reveal),
                    self.config.theme.line_widths.outlines_and_dividers,
                )
                .rounded(self.notification_appearance.frame.corner_radius_px),
            )
            .color(surface.text.scale_alpha(self.reveal))
            .shadow(Shadow {
                color: shadow.color.scale_alpha(self.reveal),
                ..shadow
            })
    }
}

impl<Routed> ToastCard<'_, Routed> {
    fn body(&self, body: &str) -> Element<'static, NotificationMessage> {
        let font = &self.config.theme.font;
        MarkupText::new(
            body,
            resolved_text_face(font),
            self.card_surface(PointerPresence::NotPointedAt).color,
        )
        .size(font.small_text_size_px)
        .block_spacing(self.config.theme.spacing.item_gap)
        .column_gap(self.config.theme.spacing.group_gap)
        .corner_radius(self.notification_appearance.frame.corner_radius_px)
        .into()
    }

    fn header_row<'view>(&self, text: Color) -> Row<'view, NotificationMessage> {
        let font = &self.config.theme.font;
        let started = match &self.notif.kind {
            ToastKind::Event { at, .. } => *at,
            ToastKind::Ongoing { since, .. } => *since,
        };
        let small_text = |content: String| {
            panel_text(font, content)
                .size(font.small_text_size_px)
                .font(resolved_font_faces(font).regular)
                .color(text)
        };
        let dot_color = severity_color(&self.extended_palette, self.notif.data.severity)
            .scale_alpha(self.reveal);
        let mut header = Row::new()
            .spacing(self.config.theme.spacing.item_gap)
            .align_y(Alignment::Center)
            .push(
                IconGlyph::from(Phosphor::Circle(Weight::Fill))
                    .view(font.small_text_size_px, move |_| dot_color),
            );
        if let NotifyingAppName::Named(app_name) = &self.notif.data.app_name {
            header = header.push(small_text(app_name.clone()));
        }
        header
            .push(space::horizontal())
            .push(small_text(relative_moment_text(
                DateTime::<Utc>::from(started),
                DateTime::from(self.now),
                self.config.calendar.locale,
            )))
    }

    fn column<'view>(&self, text: Color) -> Column<'view, NotificationMessage> {
        let data = &self.notif.data;
        let font = &self.config.theme.font;

        let mut column = Column::new()
            .spacing(self.config.theme.spacing.item_gap)
            .push(self.header_row(text))
            .push(
                panel_text(font, data.summary.clone())
                    .color(text)
                    .font(resolved_font_faces(font).bold)
                    .width(Length::Fill),
            );
        if let NotificationBody::Text(body) = &data.body {
            column = column.push(self.body(body));
        }
        if let CardImage::Preview { icon, .. } = &self.notif.icons.image {
            column = column.push(preview_widget(
                icon,
                self.icon_catalog,
                self.config,
                TOAST_PREVIEW_MAX_HEIGHT_PX,
                self.reveal,
                text,
            ));
        }
        if let NotificationProgress::Measured(progress) = data.progress {
            column = column.push(progress_widget(
                progress,
                severity_color(&self.extended_palette, data.severity),
                self.extended_palette.background.strong.color,
                self.config.theme.line_widths.sliders_progress_and_markers,
            ));
        }
        if let ReplyPrompt::Offered {
            placeholder,
            submit,
        } = &data.reply
        {
            column = column.push(self.reply_row(placeholder, submit.clone()));
        }
        let action_buttons = self.action_buttons();
        if !action_buttons.is_empty() {
            column = column.push(
                Row::with_children(action_buttons)
                    .spacing(self.config.theme.spacing.item_gap)
                    .align_y(Alignment::Center),
            );
        }
        column
    }
}

#[allow(clippy::cast_possible_truncation)]
fn progress_widget<'view>(
    progress: Ratio,
    bar: Color,
    track: Color,
    thickness: f32,
) -> Element<'view, NotificationMessage> {
    progress_bar(0.0..=1.0, progress.get::<ratio>() as f32)
        .girth(thickness)
        .style(move |_| progress_bar::Style {
            background: track.into(),
            bar: bar.into(),
            border: pill_corners(thickness),
        })
        .into()
}
