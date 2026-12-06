use corredo::theming::{pill_corners, thin_outline};

use crate::{
    glyph_icons::{
        glyph_button::glyph_button,
        phosphor::{Phosphor, Weight},
    },
    notification_toasts::ongoing_toast::ToastMuting,
};
mod toast_card_actions;
pub mod toast_card_icons;

use std::time::SystemTime;

use chrono::{DateTime, Utc};
use corredo::changing_text::MarkupText;
use iced::{
    Alignment, Color, Element, Length, Shadow, Theme,
    theme::palette::{Extended, Pair},
    widget::{Column, Row, container, mouse_area, progress_bar, space},
};
use sottomano_system_readings::desktop_notifications::notification_data::{
    NotifAction, NotificationBody, NotificationProgress, NotifyingAppName, ReplyPrompt,
};
use sottomano_toml_config::{Config, severity::Severity};
use uom::si::{f64::Ratio, ratio::ratio};

use self::toast_card_icons::{CardImage, icon_slot, preview_widget};
use super::{Notification, toast_card_backdrop::ToastCardBackdrop, toast_lifecycle::ToastKind};
use crate::{
    hover_cards::PointerPresence,
    icon_catalog::drawable_icon_catalog::IconCatalog,
    localized_text::localized_durations::relative_moment_text,
    notification_toasts::{
        toast_messages::{NotificationMessage, ToastActivationMessage, ToastLifecycleMessage},
        typing_under_cards::CardBackgroundFade,
    },
    shell_theme::{
        shell_layer_appearance::LayerAppearance,
        themed_text::{panel_text, resolved_font_faces, resolved_text_face},
    },
};

#[derive(Debug, Clone, Copy)]
struct FamilyShades {
    base: Pair,
    strong: Pair,
}

fn family_shades(palette: &Extended, severity: Severity) -> FamilyShades {
    match severity {
        Severity::Quiet => FamilyShades {
            base: palette.secondary.base,
            strong: palette.secondary.strong,
        },
        Severity::Normal => FamilyShades {
            base: palette.primary.base,
            strong: palette.primary.strong,
        },
        Severity::Good => FamilyShades {
            base: palette.success.base,
            strong: palette.success.strong,
        },
        Severity::Warning => FamilyShades {
            base: palette.warning.base,
            strong: palette.warning.strong,
        },
        Severity::Critical => FamilyShades {
            base: palette.danger.base,
            strong: palette.danger.strong,
        },
    }
}

pub const TOAST_CARD_WIDTH_PX: f32 = 440.0;
const TOAST_PREVIEW_MAX_HEIGHT_PX: f32 = 180.0;

pub struct ToastCard<'toast, Routed> {
    notif: &'toast Notification<Routed>,
    icon_catalog: &'toast IconCatalog,
    config: &'toast Config,
    theme: &'toast Theme,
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
        theme: &'toast Theme,
        notification_appearance: LayerAppearance,
        panel_appearance: LayerAppearance,
        now: SystemTime,
    ) -> Self {
        Self {
            notif,
            icon_catalog,
            config,
            theme,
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
        let id = card.notif.data.id;
        let style = card.style(PointerPresence::NotPointedAt);
        let text = style.text_color.unwrap_or_default();
        let mut body_row = Row::new()
            .spacing(card.config.theme.spacing.group_gap)
            .align_y(Alignment::Center);
        if let Some(icon) = icon_slot(&card.notif.icons, card.icon_catalog, card.reveal, text) {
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
                    id,
                    pointer_presence: PointerPresence::PointedAt,
                },
            ))
            .on_exit(NotificationMessage::Lifecycle(
                ToastLifecycleMessage::HoverChanged {
                    id,
                    pointer_presence: PointerPresence::NotPointedAt,
                },
            ))
            .on_press(NotificationMessage::Activation(
                ToastActivationMessage::BodyClicked(id),
            ))
            .on_right_press(NotificationMessage::Lifecycle(
                ToastLifecycleMessage::Dismiss(id),
            ))
            .into()
    }
}

impl<Routed> ToastCard<'_, Routed> {
    fn with_mute_button<'view>(
        &self,
        title: Row<'view, NotificationMessage>,
        text: Color,
    ) -> Row<'view, NotificationMessage> {
        match &self.notif.kind {
            ToastKind::Ongoing {
                muting: ToastMuting::Mutes(_),
                ..
            } => title.push(glyph_button(
                Phosphor::BellSlash(Weight::Regular),
                self.config.theme.font.icon_size_px,
                move |_| text,
                NotificationMessage::Lifecycle(ToastLifecycleMessage::MuteSource(
                    self.notif.data.id,
                )),
            )),
            ToastKind::Ongoing { .. } | ToastKind::Event { .. } => title,
        }
    }

    fn card_surface(&self, pointer_presence: PointerPresence) -> Pair {
        let background = self.theme.extended_palette().background;
        match pointer_presence {
            PointerPresence::PointedAt => background.strong,
            PointerPresence::NotPointedAt => background.weak,
        }
    }

    fn style(&self, pointer_presence: PointerPresence) -> container::Style {
        let surface = self.card_surface(pointer_presence);
        let severity = family_shades(self.theme.extended_palette(), self.notif.data.severity);
        let opacity = match pointer_presence {
            PointerPresence::PointedAt => 1.0,
            PointerPresence::NotPointedAt => self.notification_appearance.frame.opacity,
        };
        let outline = match pointer_presence {
            PointerPresence::PointedAt => severity.strong.color,
            PointerPresence::NotPointedAt => severity.base.color,
        };
        let shadow = self.notification_appearance.frame.lifted_drop_shadow();
        container::Style::default()
            .background(surface.color.scale_alpha(opacity * self.reveal))
            .border(
                thin_outline(
                    outline.scale_alpha(self.reveal),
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

    fn column<'view>(&self, text: Color) -> Column<'view, NotificationMessage> {
        let data = &self.notif.data;
        let font = &self.config.theme.font;

        let button_actions: Vec<&NotifAction> = data
            .actions
            .iter()
            .filter(|offered_action| {
                offered_action.key != "default" && !offered_action.label.trim().is_empty()
            })
            .filter(|offered_action| {
                offered_action.key != "move"
                    || !self.notif.place.window_focus.makes_move_pointless()
            })
            .collect();
        let previewed_file = self.notif.icons.previewed_file();
        let has_actions = !button_actions.is_empty() || previewed_file.is_some();
        let now = self.now;
        let has_body = data.body != NotificationBody::Bodiless;
        let started = match &self.notif.kind {
            ToastKind::Event { at, .. } => *at,
            ToastKind::Ongoing { since, .. } => *since,
        };
        let reltime = relative_moment_text(
            DateTime::<Utc>::from(started),
            DateTime::from(now),
            self.config.calendar.locale,
        );
        let reltime_span = || {
            panel_text(font, reltime.clone())
                .size(font.small_text_size_px)
                .font(resolved_font_faces(font).regular)
                .color(text)
        };

        let mut title = Row::new()
            .spacing(self.config.theme.spacing.group_gap)
            .align_y(Alignment::Center)
            .push(
                panel_text(font, data.summary.clone())
                    .color(text)
                    .font(resolved_font_faces(font).bold)
                    .width(Length::Fill),
            );
        if let NotifyingAppName::Named(app_name) = &data.app_name {
            title = title.push(
                panel_text(font, app_name.clone())
                    .size(font.small_text_size_px)
                    .font(resolved_font_faces(font).regular)
                    .color(text),
            );
        }
        if !has_actions && !has_body {
            title = title.push(reltime_span());
        }
        title = self.with_mute_button(title, text);

        let mut column = Column::new()
            .spacing(self.config.theme.spacing.item_gap)
            .push(title);
        if let NotificationBody::Text(body) = &data.body {
            let body = Row::new()
                .spacing(self.config.theme.spacing.group_gap)
                .align_y(Alignment::End)
                .push(self.body(body));
            column = column.push(if has_actions {
                body
            } else {
                body.push(reltime_span())
            });
        }
        if let CardImage::Preview { icon, .. } = &self.notif.icons.image {
            column = column.push(preview_widget(
                icon,
                self.icon_catalog,
                TOAST_PREVIEW_MAX_HEIGHT_PX,
                self.reveal,
                text,
            ));
        }
        if let NotificationProgress::Measured(progress) = data.progress {
            column = column.push(progress_widget(
                progress,
                family_shades(self.theme.extended_palette(), self.notif.data.severity)
                    .base
                    .color,
                self.theme.extended_palette().background.strong.color,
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
        if has_actions {
            let actions = self
                .actions_row(&button_actions, previewed_file)
                .push(space::horizontal());
            column = column.push(actions.push(reltime_span()));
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
