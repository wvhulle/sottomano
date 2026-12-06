use std::iter::once;

use corredo::theming::{
    FrameBackground, FrameStyle, background_color, background_strong_color, danger_color,
    warning_color,
};
use iced::{
    Background, Border, Element, Length,
    border::Radius,
    widget::{Column, container, rule, text},
};
use sottomano_toml_config::severity::Severity;

use super::HoverCardContent;
use crate::{
    hover_cards::{
        PopupMessage, PressAction,
        hover_card_body::{
            SectionTitle,
            hover_card_source_delivery::{AlertLine, AlertReach, SectionSource},
        },
    },
    shell_theme::themed_text::panel_text,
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
        let alert_views = alerts.iter().map(|alert| {
            let reach_text = match alert.reach {
                AlertReach::AlsoFromMenuHandle => "also while its menu is closed",
                AlertReach::WhileShownOrPinned => "only while shown or pinned",
            };
            let alert_column: Element<'static, PopupMessage> = Column::with_children(
                once(panel_text(&self.config.theme.font, alert.title.clone()).into())
                    .chain(alert.limits.iter().map(|limit| {
                        let limit_color = match limit.severity {
                            Severity::Critical => danger_color,
                            Severity::Quiet
                            | Severity::Normal
                            | Severity::Good
                            | Severity::Warning => warning_color,
                        };
                        self.small_text(format!("{} {}", limit.severity, limit.condition))
                            .style(move |theme| text::Style {
                                color: Some(limit_color(theme)),
                            })
                            .into()
                    }))
                    .chain(once(self.small_dim_text(reach_text.to_owned()).into())),
            )
            .spacing(self.config.theme.spacing.item_gap)
            .into();
            container(alert_column).padding(self.title_padding()).into()
        });
        self.inset(
            Column::with_children(
                self.title_rows(&SectionTitle::from("Alerts"), SectionSource::Local)
                    .into_iter()
                    .chain(alert_views),
            )
            .spacing(self.config.theme.spacing.item_gap)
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
        let recessed_edge = Column::with_children([
            rule::horizontal(edge_width)
                .style(|theme| rule::Style {
                    color: background_strong_color(theme),
                    ..rule::default(theme)
                })
                .into(),
            rule::horizontal(edge_width)
                .style(|theme| rule::Style {
                    color: background_color(theme),
                    ..rule::default(theme)
                })
                .into(),
        ]);
        let bottom_corners = Radius::from(0.0)
            .bottom_left(frame.corner_radius_px)
            .bottom_right(frame.corner_radius_px);
        Column::with_children([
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
            .width(Length::Fill)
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
