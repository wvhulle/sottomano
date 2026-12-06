use std::iter::once;

use corredo::{
    theming::{
        FrameBackground, FrameStyle, background_color, background_strong_color, danger_color,
        text_color, warning_color,
    },
    width_layout::equal_width_column,
};
use iced::{
    Background, Border, Element, Padding,
    alignment::Vertical,
    border::Radius,
    widget::{Column, container, row, rule, text},
};
use sottomano_toml_config::severity::Severity;

use super::HoverCardContent;
use crate::{
    glyph_icons::{
        glyph_button::glyph_button,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        PopupMessage, PressAction,
        hover_card_body::{
            SectionTitle,
            hover_card_source_delivery::{AlertLine, AlertWatch, SectionSource},
        },
    },
};

impl HoverCardContent<'_> {
    pub(super) fn attached_content(&self) -> Element<'static, PopupMessage> {
        let gestures = &self.hover_card.gestures;
        let alerts = &self.hover_card.alerts;
        let gestures_view = (!gestures.is_empty()).then(|| self.gestures_block(gestures));
        let alerts_view = (!alerts.is_empty()).then(|| self.alerts_block(alerts));
        Column::with_children(gestures_view.into_iter().chain(alerts_view))
            .spacing(self.config.theme.spacing.group_gap)
            .into()
    }

    pub(super) fn alerts_block(&self, alerts: &[AlertLine]) -> Element<'static, PopupMessage> {
        let font = &self.config.theme.font;
        let alert_views = alerts.iter().map(|alert| {
            let (reach_text, bell) = match alert.watch {
                AlertWatch::Watched => (
                    "also while its menu is closed",
                    Phosphor::Bell(Weight::Fill),
                ),
                AlertWatch::Unwatched => (
                    "only while shown or pinned",
                    Phosphor::Bell(Weight::Regular),
                ),
            };
            let title_row = row([
                glyph_button(
                    bell,
                    font.icon_size_px,
                    text_color,
                    PopupMessage::ToggleAlertWatch {
                        indicator: alert.indicator.clone(),
                        current: alert.watch,
                    },
                ),
                self.bold_title(&alert.title).into(),
            ])
            .spacing(self.config.theme.spacing.item_gap)
            .align_y(Vertical::Center);
            let limit_rows = alert.limits.iter().map(|limit| {
                let limit_color = match limit.severity {
                    Severity::Critical => danger_color,
                    Severity::Quiet | Severity::Normal | Severity::Good | Severity::Warning => {
                        warning_color
                    }
                };
                self.small_text(format!("{}: {}", limit.severity, limit.condition))
                    .style(move |theme| text::Style {
                        color: Some(limit_color(theme)),
                    })
                    .into()
            });
            let details = Column::with_children(
                limit_rows.chain(once(self.small_dim_text(reach_text.to_owned()).into())),
            )
            .padding(Padding::ZERO.left(font.icon_size_px + self.config.theme.spacing.item_gap));
            Column::with_children([title_row.into(), details.into()])
                .spacing(self.config.theme.spacing.item_gap)
                .into()
        });
        self.inset(
            container(
                Column::with_children(alert_views).spacing(self.config.theme.spacing.group_gap),
            )
            .padding(self.title_padding())
            .into(),
        )
    }

    pub(super) fn gestures_block(
        &self,
        gestures: &[PressAction],
    ) -> Element<'static, PopupMessage> {
        self.inset(
            Column::with_children(
                self.title_rows(&SectionTitle::from("Gestures"), SectionSource::Local)
                    .into_iter()
                    .chain(once(self.press_actions_table(gestures))),
            )
            .spacing(self.config.theme.spacing.item_gap)
            .into(),
        )
    }

    pub(super) fn attached_panel(
        &self,
        attached_content: Element<'static, PopupMessage>,
        frame: FrameStyle,
    ) -> Element<'static, PopupMessage> {
        let edge_width = self.config.theme.line_widths.outlines_and_dividers;
        let recessed_edge = equal_width_column([
            rule::horizontal(edge_width).style(|theme| rule::Style {
                color: background_strong_color(theme),
                ..rule::default(theme)
            }),
            rule::horizontal(edge_width).style(|theme| rule::Style {
                color: background_color(theme),
                ..rule::default(theme)
            }),
        ]);
        let bottom_corners = Radius::from(0.0)
            .bottom_left(frame.corner_radius_px)
            .bottom_right(frame.corner_radius_px);
        equal_width_column([
            recessed_edge.into(),
            self.attached_block(attached_content, frame, bottom_corners),
        ])
        .into()
    }

    pub(super) fn attached_block(
        &self,
        attached_content: Element<'static, PopupMessage>,
        frame: FrameStyle,
        corners: Radius,
    ) -> Element<'static, PopupMessage> {
        let weak_frame = FrameStyle {
            background: FrameBackground::Weak,
            ..frame
        };
        container(attached_content)
            .padding(self.shell_padding())
            .style(move |theme| container::Style {
                background: Some(Background::Color(weak_frame.fill_color(theme))),
                border: Border {
                    radius: corners,
                    ..Border::default()
                },
                ..container::Style::default()
            })
            .into()
    }
}
