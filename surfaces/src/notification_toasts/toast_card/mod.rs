use corredo::{theming::pill_corners, width_layout::equal_width_grid};
use sottomano_shell_themes::layer_appearance::LayerAppearance;

mod toast_card_actions;
pub mod toast_card_icons;

use std::time::SystemTime;

use chrono::{DateTime, Utc};
use corredo::changing_text::MarkupText;
use iced::{
    Alignment, Color, Degrees, Element, Length, Shadow, border,
    gradient::Linear,
    theme::palette::{Extended, Pair},
    widget::{Column, Row, container, mouse_area, progress_bar, space},
};
use sottomano_system_readings::desktop_notifications::notification_data::{
    NotificationBody, NotificationProgress, NotifyingAppName, ReplyPrompt,
};
use sottomano_toml_config::{Config, severity::Severity};
use uom::si::{f64::Ratio, ratio::ratio};

use self::toast_card_icons::{
    CardImage, HeaderIcon, TOAST_IMAGE_SIZE_PX, icon_widget, preview_widget,
};
use super::{Notification, toast_card_backdrop::ToastCardBackdrop, toast_lifecycle::ToastKind};
use crate::{
    hover_cards::PointerPresence,
    icon_catalog::drawable_icon_catalog::IconCatalog,
    localized_text::localized_durations::relative_moment_text,
    notification_toasts::{
        toast_messages::{NotificationMessage, ToastActivationMessage, ToastLifecycleMessage},
        typing_under_cards::CardBackgroundFade,
    },
    shell_theme::themed_text::{panel_text, resolved_font_faces, resolved_text_face},
};

struct CardSurface {
    start: Color,
    end: Color,
    text: Color,
    control: Pair,
    progress_track: Color,
}

impl CardSurface {
    fn severity_gradient(palette: &Extended, severity: Severity) -> Self {
        match severity {
            Severity::Quiet => Self {
                start: palette.background.strong.color,
                end: palette.background.weak.color,
                text: palette.background.strong.text,
                progress_track: if palette.is_dark {
                    palette.background.strongest.color
                } else {
                    palette.background.base.color
                },
                control: if palette.is_dark {
                    palette.background.strongest
                } else {
                    palette.background.base
                },
            },
            Severity::Normal => Self {
                start: palette.primary.base.color,
                end: palette.primary.strong.color,
                text: palette.primary.base.text,
                progress_track: palette.primary.weak.color,
                control: palette.background.base,
            },
            Severity::Warning => Self {
                start: palette.warning.base.color,
                end: palette.warning.strong.color,
                text: palette.warning.base.text,
                progress_track: palette.warning.weak.color,
                control: palette.background.base,
            },
            Severity::Critical => Self {
                start: palette.danger.base.color,
                end: palette.danger.strong.color,
                text: palette.danger.base.text,
                progress_track: palette.danger.weak.color,
                control: palette.background.base,
            },
        }
    }
}

const GRADIENT_ANGLE: Degrees = Degrees(120.0);
pub const TOAST_CARD_WIDTH_PX: f32 = 440.0;
const TOAST_PREVIEW_MAX_HEIGHT_PX: f32 = 180.0;

pub struct ToastCard<'toast, Routed> {
    notif: &'toast Notification<Routed>,
    icon_catalog: &'toast IconCatalog,
    config: &'toast Config,
    extended_palette: Extended,
    notification_appearance: LayerAppearance,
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
        now: SystemTime,
    ) -> Self {
        Self {
            notif,
            icon_catalog,
            config,
            extended_palette,
            notification_appearance,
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

        let framed_card = container(card.column(text))
            .width(Length::Fixed(TOAST_CARD_WIDTH_PX))
            .padding(card.config.theme.spacing.group_gap)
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
    fn card_surface(&self) -> CardSurface {
        CardSurface::severity_gradient(&self.extended_palette, self.notif.data.severity)
    }

    fn style(&self, pointer_presence: PointerPresence) -> container::Style {
        let surface = self.card_surface();
        let opacity = match pointer_presence {
            PointerPresence::PointedAt => 1.0,
            PointerPresence::NotPointedAt => self.notification_appearance.frame.opacity,
        };
        let corners = border::rounded(self.notification_appearance.frame.corner_radius_px);
        let outline = match pointer_presence {
            PointerPresence::PointedAt => corners
                .color(surface.text.scale_alpha(self.reveal))
                .width(self.config.theme.line_widths.outlines_and_dividers),
            PointerPresence::NotPointedAt => corners,
        };
        let shadow = self.notification_appearance.frame.lifted_drop_shadow();
        let gradient = Linear::new(GRADIENT_ANGLE)
            .add_stop(0.0, surface.start)
            .add_stop(1.0, surface.end)
            .scale_alpha(opacity * self.reveal);
        container::Style::default()
            .background(gradient)
            .border(outline)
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
        MarkupText::new(body, resolved_text_face(font), self.card_surface().start)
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
        let mut header = Row::new()
            .spacing(self.config.theme.spacing.item_gap)
            .align_y(Alignment::Center);
        if let HeaderIcon::Shown(icon) = &self.notif.icons.header_icon {
            header = header.push(icon_widget(
                icon,
                self.icon_catalog,
                self.config,
                font.icon_size_px,
                self.reveal,
                text,
            ));
        }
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

        let spacing = &self.config.theme.spacing;
        let mut message_text = Column::new()
            .spacing(spacing.item_gap)
            .width(Length::Fill)
            .push(
                panel_text(font, data.summary.clone())
                    .color(text)
                    .font(resolved_font_faces(font).bold)
                    .width(Length::Fill),
            );
        if let NotificationBody::Text(body) = &data.body {
            message_text = message_text.push(self.body(body));
        }
        let mut illustrated_message = Row::new().spacing(spacing.group_gap).push(message_text);
        if let CardImage::Icon(image) = &self.notif.icons.image {
            illustrated_message = illustrated_message.push(icon_widget(
                image,
                self.icon_catalog,
                self.config,
                TOAST_IMAGE_SIZE_PX,
                self.reveal,
                text,
            ));
        }
        let mut column = Column::new().spacing(spacing.surface_inset).push(
            Column::new()
                .spacing(spacing.item_gap)
                .push(self.header_row(text))
                .push(illustrated_message),
        );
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
                self.card_surface().text,
                self.card_surface().progress_track,
                self.config.theme.line_widths.sliders_progress_and_markers,
            ));
        }
        if let ReplyPrompt::Offered { placeholder } = &data.reply {
            column = column.push(self.reply_row(placeholder));
        }
        let action_buttons = self.action_buttons();
        if !action_buttons.is_empty() {
            column = column.push(equal_width_grid(action_buttons).spacing(spacing.surface_inset));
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
