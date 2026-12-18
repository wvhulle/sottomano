use std::time::{Duration, Instant};

use corredo::{
    gauges::CountdownDial,
    press_actions::flash_on_press_text,
    theming::{danger_color, secondary_text_color},
};
use iced::{
    Color, Element,
    alignment::Vertical,
    mouse::Interaction,
    widget::{Text, row, text},
};

use super::HoverCardContent;
use crate::{
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{PopupMessage, hover_card_body::SectionBadge},
    localized_text::localized_durations::duration_text,
};

impl HoverCardContent<'_> {
    pub(super) fn badge_view(&self, badge: SectionBadge) -> Element<'static, PopupMessage> {
        let glyph_size = self.config.theme.font.small_text_size_px;
        let labelled = |label: Text<'static>,
                        glyph: Phosphor,
                        glyph_color: fn(&iced::Theme) -> iced::Color| {
            row([
                label.into(),
                IconGlyph::from(glyph).view(glyph_size, glyph_color),
            ])
            .spacing(self.config.theme.spacing.item_gap)
            .align_y(Vertical::Center)
            .into()
        };
        let dim_labelled = |label: &'static str, glyph: Phosphor| {
            labelled(
                self.small_dim_text(label.to_owned()),
                glyph,
                secondary_text_color,
            )
        };
        let locale = self.config.calendar.locale;
        match badge {
            SectionBadge::Poll {
                period,
                received_at,
            } => self.refreshable_dial(
                format!("poll {}", duration_text(period, locale)),
                period,
                received_at,
            ),
            SectionBadge::PushPoll {
                period,
                received_at,
            } => self.refreshable_dial(
                format!("push, poll {}", duration_text(period, locale)),
                period,
                received_at,
            ),
            SectionBadge::Push => dim_labelled("push", Phosphor::Pulse(Weight::Regular)),
            SectionBadge::ReadOnce => dim_labelled("read once", Phosphor::PushPin(Weight::Regular)),
            SectionBadge::Expected => {
                dim_labelled("expected", Phosphor::HourglassMedium(Weight::Regular))
            }
            SectionBadge::Loading => {
                dim_labelled("loading", Phosphor::HourglassMedium(Weight::Regular))
            }
            SectionBadge::Unread => dim_labelled("unread", Phosphor::Prohibit(Weight::Regular)),
            SectionBadge::Shell => dim_labelled("shell", Phosphor::Desktop(Weight::Regular)),
            SectionBadge::Failed => labelled(
                self.small_text("failed".to_owned())
                    .style(|theme: &iced::Theme| text::Style {
                        color: Some(danger_color(theme)),
                    }),
                Phosphor::Warning(Weight::Regular),
                danger_color,
            ),
        }
    }

    fn refreshable_dial(
        &self,
        label_text: String,
        refresh_period: Duration,
        received_at: Instant,
    ) -> Element<'static, PopupMessage> {
        let glyph_size = self.config.theme.font.small_text_size_px;
        Element::from(
            flash_on_press_text(
                row([
                    self.small_dim_text(label_text).into(),
                    CountdownDial::new(
                        self.clock
                            .instant
                            .checked_duration_since(received_at)
                            .expect("a value is received no later than the clock that reads it"),
                        refresh_period,
                        self.clock.instant,
                        glyph_size,
                    )
                    .view(),
                ])
                .spacing(self.config.theme.spacing.item_gap)
                .align_y(Vertical::Center),
                (),
                |()| PopupMessage::RefreshHoveredIndicator,
                self.config.theme.line_widths.outlines_and_dividers,
                Color::from(self.config.theme.palette.highlight.components),
            )
            .hold(self.config.hover_cards.copy_flash_duration)
            .interaction(Interaction::Pointer),
        )
    }
}
