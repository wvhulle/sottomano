use corredo::{
    theming::{
        FrameBackground, FrameStyle, background_color, background_strong_color, danger_color,
        text_color, warning_color,
    },
    width_layout::equal_width_column,
};
use iced::{
    Background, Border, Color, Element, Length, Padding, Theme,
    alignment::Vertical,
    border::Radius,
    widget::{Column, container, row, rule, text},
};
use sottomano_toml_config::severity::Severity;

use super::{CardBlockOrder, HoverCardContent};
use crate::{
    glyph_icons::{
        glyph_button::glyph_button,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        IconGlyph, PopupMessage, PressAction,
        hover_card_body::shown_hover_card::{AlertLine, AlertWatch, KeyChordAction},
        hover_card_content::secondary_text_color,
    },
};

impl HoverCardContent<'_> {
    pub(super) fn attached_content(&self) -> Element<'static, PopupMessage> {
        let gestures = &self.hover_card.gestures;
        let keybinds = &self.hover_card.keybinds;
        let alerts = &self.hover_card.alerts;
        let gestures_view = (!gestures.is_empty()).then(|| self.gestures_block(gestures));
        let keybinds_view = (!keybinds.is_empty()).then(|| self.keybinds_block(keybinds));
        let alerts_view = (!alerts.is_empty()).then(|| self.alerts_block(alerts));
        Column::with_children(
            gestures_view
                .into_iter()
                .chain(keybinds_view)
                .chain(alerts_view),
        )
        .spacing(self.config.theme.spacing.group_gap)
        .padding(self.shell_padding())
        .into()
    }

    pub(super) fn alerts_block(&self, alerts: &[AlertLine]) -> Element<'static, PopupMessage> {
        let icon_size_px = self.config.theme.font.icon_size_px;
        let item_gap = self.config.theme.spacing.item_gap;
        let limit_indent_px = icon_size_px + item_gap;
        let alert_views = alerts.iter().map(|alert| {
            let watch_header = match alert.watch {
                AlertWatch::Watched => row([
                    glyph_button(
                        Phosphor::BellRinging(Weight::Fill),
                        icon_size_px,
                        text_color,
                        PopupMessage::ToggleAlertWatch {
                            indicator: alert.indicator.clone(),
                            current: alert.watch,
                        },
                    ),
                    self.small_text(alert.title.clone()).into(),
                ]),
                AlertWatch::Unwatched => row([
                    glyph_button(
                        Phosphor::Bell(Weight::Regular),
                        icon_size_px,
                        secondary_text_color,
                        PopupMessage::ToggleAlertWatch {
                            indicator: alert.indicator.clone(),
                            current: alert.watch,
                        },
                    ),
                    self.small_dim_text(alert.title.clone()).into(),
                ]),
            }
            .spacing(item_gap)
            .align_y(Vertical::Center);
            let limit_rows = alert.limits.iter().map(|limit| {
                let severity_glyph = match limit.severity {
                    Severity::Critical => Phosphor::WarningOctagon(Weight::Fill),
                    Severity::Quiet | Severity::Normal | Severity::Good | Severity::Warning => {
                        Phosphor::Warning(Weight::Fill)
                    }
                };
                let limit_color: fn(&Theme) -> Color = match limit.severity {
                    Severity::Critical => danger_color,
                    Severity::Quiet | Severity::Normal | Severity::Good | Severity::Warning => {
                        warning_color
                    }
                };
                row([
                    IconGlyph::from(severity_glyph).view(icon_size_px, limit_color),
                    self.small_text(limit.condition.clone())
                        .style(move |theme| text::Style {
                            color: Some(limit_color(theme)),
                        })
                        .into(),
                ])
                .spacing(item_gap)
                .align_y(Vertical::Center)
                .into()
            });
            if alert.limits.is_empty() {
                return watch_header.into();
            }
            let indented_limits = container(Column::with_children(limit_rows).spacing(item_gap))
                .padding(Padding::ZERO.left(limit_indent_px));
            Column::with_children([watch_header.into(), indented_limits.into()])
                .spacing(item_gap)
                .into()
        });
        self.inset(Column::with_children(alert_views).spacing(item_gap).into())
    }

    pub(super) fn keybinds_block(
        &self,
        keybinds: &[KeyChordAction],
    ) -> Element<'static, PopupMessage> {
        let font = &self.config.theme.font;
        let item_gap = self.config.theme.spacing.item_gap;
        let keybind_rows = keybinds.iter().map(|keybind| {
            row([
                container(
                    IconGlyph::from(Phosphor::Keyboard(Weight::Regular))
                        .view(font.small_text_size_px, secondary_text_color),
                )
                .width(font.icon_size_px)
                .into(),
                self.small_text(keybind.chord.clone()).into(),
                self.small_dim_text(keybind.does.clone().into_owned())
                    .into(),
            ])
            .spacing(item_gap)
            .align_y(Vertical::Center)
            .into()
        });
        self.inset(Column::with_children(keybind_rows).spacing(item_gap).into())
    }

    pub(super) fn gestures_block(
        &self,
        gestures: &[PressAction],
    ) -> Element<'static, PopupMessage> {
        self.inset(self.press_actions_table(gestures))
    }

    pub(super) fn attached_panel(
        &self,
        attached_content: Element<'static, PopupMessage>,
        frame: FrameStyle,
    ) -> Element<'static, PopupMessage> {
        let square_corners = Radius::from(0.0);
        let edged_blocks = match self.block_order {
            CardBlockOrder::TitleOnTop => [
                self.recessed_edge(),
                recessed_block(
                    attached_content,
                    frame,
                    square_corners.bottom(frame.corner_radius_px),
                ),
            ],
            CardBlockOrder::GesturesOnTop => [
                recessed_block(
                    attached_content,
                    frame,
                    square_corners.top(frame.corner_radius_px),
                ),
                self.recessed_edge(),
            ],
        };
        equal_width_column(edged_blocks).width(Length::Fill).into()
    }

    pub(super) fn recessed_edge(&self) -> Element<'static, PopupMessage> {
        let edge_width = self.config.theme.line_widths.outlines_and_dividers;
        equal_width_column([
            rule::horizontal(edge_width).style(|theme| rule::Style {
                color: background_strong_color(theme),
                ..rule::default(theme)
            }),
            rule::horizontal(edge_width).style(|theme| rule::Style {
                color: background_color(theme),
                ..rule::default(theme)
            }),
        ])
        .into()
    }
}

pub(super) fn recessed_block(
    block_content: Element<'static, PopupMessage>,
    frame: FrameStyle,
    corners: Radius,
) -> Element<'static, PopupMessage> {
    let weak_frame = FrameStyle {
        background: FrameBackground::Weak,
        ..frame
    };
    container(block_content)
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
