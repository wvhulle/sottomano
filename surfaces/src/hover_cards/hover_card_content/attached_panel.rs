use std::iter;

use corredo::{
    data_tables::{SpannableRow, auto_width_spanning_grid},
    theming::{
        FrameBackground, FrameStyle, background_color, danger_color, outline_color, text_color,
        warning_color,
    },
    width_layout::equal_width_column,
};
use iced::{
    Background, Border, Color, Element, Theme,
    alignment::{Horizontal, Vertical},
    border::Radius,
    widget::{Column, Space, container, row, rule, text},
};
use sottomano_system_commands::desktop_notifications::alert_sound_policy::{
    ToastActions, unshown_sound_choice, urgency_chime,
};
use sottomano_toml_config::{notification_categories::NotificationCategory, severity::Severity};

use super::{CardBlockOrder, HoverCardContent};
use crate::{
    glyph_icons::{
        glyph_button::glyph_button,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        IconGlyph, PopupMessage, PressAction,
        hover_card_body::shown_hover_card::{AlertLine, AlertWatch, KeyChordAction, LimitLine},
        hover_card_content::secondary_text_color,
    },
    indicator_group_identity::IndicatorGroupInstance,
    shell_theme::themed_text::column_heading,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum SunkenJoin {
    BelowContent,
    AboveContent,
    Alone,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StackPosition {
    Sole,
    Leading,
    Inner,
    Trailing,
}

impl StackPosition {
    fn of_block(block_index: usize, block_count: usize) -> Self {
        if block_count == 1 {
            StackPosition::Sole
        } else if block_index == 0 {
            StackPosition::Leading
        } else if block_index + 1 == block_count {
            StackPosition::Trailing
        } else {
            StackPosition::Inner
        }
    }

    fn corners(self, join: SunkenJoin, frame: FrameStyle) -> Radius {
        let square_corners = Radius::from(0.0);
        let rounded_top = square_corners.top(frame.corner_radius_px);
        let rounded_bottom = square_corners.bottom(frame.corner_radius_px);
        match self {
            StackPosition::Sole => match join {
                SunkenJoin::Alone => frame.corner_radius(),
                SunkenJoin::AboveContent => rounded_top,
                SunkenJoin::BelowContent => rounded_bottom,
            },
            StackPosition::Leading => match join {
                SunkenJoin::Alone | SunkenJoin::AboveContent => rounded_top,
                SunkenJoin::BelowContent => square_corners,
            },
            StackPosition::Trailing => match join {
                SunkenJoin::Alone | SunkenJoin::BelowContent => rounded_bottom,
                SunkenJoin::AboveContent => square_corners,
            },
            StackPosition::Inner => square_corners,
        }
    }
}

impl HoverCardContent<'_> {
    fn sunken_contents(&self) -> Vec<Element<'static, PopupMessage>> {
        let gestures = &self.hover_card.gestures;
        let keybinds = &self.hover_card.keybinds;
        let alerts = &self.hover_card.alerts;
        let press_hints: Vec<Element<'static, PopupMessage>> =
            if gestures.is_empty() && keybinds.is_empty() {
                Vec::new()
            } else {
                let gestures_view = (!gestures.is_empty()).then(|| self.gestures_block(gestures));
                let keybinds_view = (!keybinds.is_empty()).then(|| self.keybinds_block(keybinds));
                vec![
                    Column::with_children(gestures_view.into_iter().chain(keybinds_view))
                        .spacing(self.config.theme.spacing.group_gap)
                        .padding(self.shell_padding())
                        .into(),
                ]
            };
        let alert_rules: Vec<Element<'static, PopupMessage>> = if alerts.is_empty() {
            Vec::new()
        } else {
            vec![
                container(self.alerts_block(alerts))
                    .padding(self.shell_padding())
                    .into(),
            ]
        };
        match self.block_order {
            CardBlockOrder::TitleOnTop => alert_rules.into_iter().chain(press_hints).collect(),
            CardBlockOrder::GesturesOnTop => press_hints.into_iter().chain(alert_rules).collect(),
        }
    }

    pub(super) fn sunken_stack(
        &self,
        join: SunkenJoin,
        frame: FrameStyle,
    ) -> Element<'static, PopupMessage> {
        let contents = self.sunken_contents();
        let block_count = contents.len();
        let blocks = contents
            .into_iter()
            .enumerate()
            .flat_map(|(block_index, content)| {
                let stack_position = StackPosition::of_block(block_index, block_count);
                let leading_edge = match stack_position {
                    StackPosition::Sole | StackPosition::Leading => match join {
                        SunkenJoin::BelowContent => vec![self.recessed_edge()],
                        SunkenJoin::AboveContent | SunkenJoin::Alone => Vec::new(),
                    },
                    StackPosition::Inner | StackPosition::Trailing => vec![self.recessed_edge()],
                };
                leading_edge.into_iter().chain(iter::once(recessed_block(
                    content,
                    frame,
                    stack_position.corners(join, frame),
                )))
            });
        let trailing_edge = match join {
            SunkenJoin::AboveContent => vec![self.recessed_edge()],
            SunkenJoin::BelowContent | SunkenJoin::Alone => Vec::new(),
        };
        equal_width_column(blocks.chain(trailing_edge)).into()
    }

    fn alert_title_cell(&self, alert: &AlertLine) -> Element<'static, PopupMessage> {
        let icon_size_px = self.config.theme.font.icon_size_px;
        let instance_label = match &alert.indicator.group.instance {
            IndicatorGroupInstance::Sole => Vec::new(),
            IndicatorGroupInstance::Durable(instance_name)
            | IndicatorGroupInstance::Session {
                durable: instance_name,
                ..
            } => vec![self.small_dim_text(instance_name.to_string()).into()],
        };
        let toggle_watch = PopupMessage::ToggleAlertWatch {
            indicator: alert.indicator.clone(),
            current: alert.watch,
        };
        match alert.watch {
            AlertWatch::Watched => row([
                glyph_button(
                    Phosphor::BellRinging(Weight::Fill),
                    icon_size_px,
                    text_color,
                    toggle_watch,
                ),
                self.small_text(alert.title.clone()).into(),
            ]),
            AlertWatch::Unwatched => row([
                glyph_button(
                    Phosphor::Bell(Weight::Regular),
                    icon_size_px,
                    secondary_text_color,
                    toggle_watch,
                ),
                self.small_dim_text(alert.title.clone()).into(),
            ]),
        }
        .extend(instance_label)
        .spacing(self.config.theme.spacing.item_gap)
        .align_y(Vertical::Center)
        .into()
    }

    fn limit_cells(
        &self,
        alert: &AlertLine,
        limit: &LimitLine,
    ) -> [Element<'static, PopupMessage>; 2] {
        let icon_size_px = self.config.theme.font.icon_size_px;
        let item_gap = self.config.theme.spacing.item_gap;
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
        let limit_sound = unshown_sound_choice(
            &alert.sound_request,
            &NotificationCategory::Unspecified,
            urgency_chime(limit.severity, ToastActions::Actionless),
            &self.config.toast_sounds,
        );
        [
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
            .into(),
            row([
                glyph_button(
                    Phosphor::SpeakerHigh(Weight::Regular),
                    icon_size_px,
                    secondary_text_color,
                    PopupMessage::PreviewSound(limit_sound.clone()),
                ),
                self.small_dim_text(limit_sound.to_string()).into(),
            ])
            .spacing(item_gap)
            .align_y(Vertical::Center)
            .into(),
        ]
    }

    pub(super) fn alerts_block(&self, alerts: &[AlertLine]) -> Element<'static, PopupMessage> {
        let alert_rows = alerts.iter().flat_map(|alert| {
            let title_cell = self.alert_title_cell(alert);
            if alert.limits.is_empty() {
                return vec![SpannableRow::Columned(vec![title_cell])];
            }
            iter::once(title_cell)
                .chain(iter::repeat_with(|| Space::new().into()))
                .zip(alert.limits.iter())
                .map(|(row_title_cell, limit)| {
                    SpannableRow::Columned(
                        iter::once(row_title_cell)
                            .chain(self.limit_cells(alert, limit))
                            .collect(),
                    )
                })
                .collect()
        });
        let font = &self.config.theme.font;
        let heading_row = SpannableRow::Columned(vec![
            column_heading(font, "Alert").into(),
            column_heading(font, "Notifies when").into(),
            column_heading(font, "Sound").into(),
        ]);
        self.inset(
            auto_width_spanning_grid(
                vec![Horizontal::Left, Horizontal::Left, Horizontal::Left],
                iter::once(heading_row).chain(alert_rows),
            )
            .column_gap(self.config.theme.spacing.group_gap)
            .row_gap(self.config.theme.spacing.item_gap)
            .cells_aligned_y(Vertical::Center)
            .into(),
        )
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

    pub(super) fn recessed_edge(&self) -> Element<'static, PopupMessage> {
        let edge_width = self.config.theme.line_widths.outlines_and_dividers;
        equal_width_column([
            rule::horizontal(edge_width).style(|theme| rule::Style {
                color: outline_color(theme),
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
