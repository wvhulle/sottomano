use corredo::theming::pill_corners;
use iced::{
    Alignment, Border, Color, Element, Length,
    theme::palette::{Pair, readable},
    widget::{Row, button, container, mouse_area, text_input},
};

use super::ToastCard;
use crate::{
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    notification_toasts::{
        action_looks::{ActionLook, ActionTone},
        ongoing_toast::{ToastIndicatorControls, ToastPanelPin},
        toast_lifecycle::ToastKind,
        toast_messages::{
            NotificationMessage, ReplyMessage, ToastActivationMessage, ToastLifecycleMessage,
        },
    },
    shell_theme::themed_text::{panel_text, resolved_font_faces},
};

struct CardButton {
    glyph: IconGlyph,
    label: String,
    tone: ActionTone,
}

struct ButtonColors {
    fill: Pair,
    glyph: Color,
}

impl<Routed> ToastCard<'_, Routed> {
    pub(super) fn action_buttons<'view>(&self) -> Vec<Element<'view, NotificationMessage>> {
        let id = &self.notif.id;
        let app_buttons = self
            .notif
            .data
            .actions
            .iter()
            .filter(|offered_action| {
                offered_action.key != "default" && !offered_action.label.trim().is_empty()
            })
            .filter(|offered_action| {
                offered_action.key != "move"
                    || !self.notif.place.window_focus.makes_move_pointless()
            })
            .map(|action| {
                let ActionLook { glyph, tone } = ActionLook::from(action.meaning);
                self.action_button(
                    CardButton {
                        glyph,
                        label: action.label.clone(),
                        tone,
                    },
                    NotificationMessage::Activation(ToastActivationMessage::ActionClicked {
                        id: id.clone(),
                        key: action.key.clone(),
                    }),
                )
            });
        let shell_buttons = self.notif.routed_actions.iter().map(|routed_action| {
            self.action_button(
                CardButton {
                    glyph: routed_action.glyph,
                    label: routed_action.label.clone(),
                    tone: routed_action.tone,
                },
                NotificationMessage::Activation(ToastActivationMessage::ActionClicked {
                    id: id.clone(),
                    key: routed_action.key.clone(),
                }),
            )
        });
        let file_buttons = self
            .notif
            .icons
            .previewed_file()
            .map(|_| {
                [
                    self.action_button(
                        CardButton {
                            glyph: Phosphor::ArrowSquareOut(Weight::Regular).into(),
                            label: "Open".to_owned(),
                            tone: ActionTone::Affirmative,
                        },
                        NotificationMessage::Lifecycle(ToastLifecycleMessage::OpenFile(id.clone())),
                    ),
                    self.action_button(
                        CardButton {
                            glyph: Phosphor::Copy(Weight::Regular).into(),
                            label: "Copy path".to_owned(),
                            tone: ActionTone::Plain,
                        },
                        NotificationMessage::Lifecycle(ToastLifecycleMessage::CopyFilePath(
                            id.clone(),
                        )),
                    ),
                ]
            })
            .into_iter()
            .flatten();
        app_buttons
            .chain(shell_buttons)
            .chain(file_buttons)
            .chain(self.indicator_control_buttons())
            .collect()
    }

    pub(super) fn reply_row<'view>(
        &self,
        placeholder: &str,
    ) -> Element<'view, NotificationMessage> {
        let id = self.notif.id.clone();
        let font = &self.config.theme.font;
        let spacing = &self.config.theme.spacing;
        let field_height = self.config.desktop_panels.height;
        let reply = move |message| {
            NotificationMessage::Lifecycle(ToastLifecycleMessage::Reply {
                id: id.clone(),
                message,
            })
        };
        let edited = reply.clone();
        let field = self.card_surface().control;
        let placeholder_color = readable(field.color, self.extended_palette.secondary.base.color);
        let selection = self.extended_palette.background.strong.color;
        let draft_input = text_input(placeholder, &self.notif.reply_draft)
            .font(resolved_font_faces(font).regular)
            .size(font.text_size_px)
            .padding([0.0, spacing.surface_inset])
            .on_input(move |draft| edited(ReplyMessage::Edited(draft)))
            .on_submit(reply(ReplyMessage::Submitted))
            .style(move |_, _| text_input::Style {
                background: Color::TRANSPARENT.into(),
                border: Border::default(),
                icon: field.text,
                placeholder: placeholder_color,
                value: field.text,
                selection,
            });
        let send_glyph = IconGlyph::from(Phosphor::PaperPlaneRight(Weight::Regular));
        let send_button = button(
            container(send_glyph.view(font.text_size_px, move |_| field.text))
                .center_y(Length::Fill),
        )
        .height(Length::Fill)
        .padding([0.0, spacing.surface_inset])
        .style(move |_, _| button::Style {
            text_color: field.text,
            ..button::Style::default()
        })
        .on_press(reply(ReplyMessage::Submitted));
        let pill = container(
            Row::new()
                .align_y(Alignment::Center)
                .push(draft_input)
                .push(send_button),
        )
        .center_y(Length::Fixed(field_height))
        .style(move |_| {
            container::Style::default()
                .background(field.color)
                .border(pill_corners(field_height))
        });
        mouse_area(pill)
            .on_enter(reply(ReplyMessage::PointerEntered))
            .on_exit(reply(ReplyMessage::PointerLeft))
            .into()
    }

    fn indicator_control_buttons<'view>(&self) -> Vec<Element<'view, NotificationMessage>> {
        let ToastKind::Ongoing {
            indicator_controls:
                ToastIndicatorControls::Controlled {
                    indicator,
                    panel_pin,
                },
            ..
        } = &self.notif.kind
        else {
            return Vec::new();
        };
        let control_button = |phosphor: Phosphor, label: &str, message| {
            self.action_button(
                CardButton {
                    glyph: IconGlyph::from(phosphor),
                    label: label.to_owned(),
                    tone: ActionTone::Plain,
                },
                NotificationMessage::Lifecycle(message),
            )
        };
        let mute_button = control_button(
            Phosphor::BellSlash(Weight::Regular),
            "Mute alerts",
            ToastLifecycleMessage::MuteIndicator(indicator.clone()),
        );
        let pin_message = ToastLifecycleMessage::TogglePanelPin(indicator.clone());
        match panel_pin {
            ToastPanelPin::Unpinned => {
                vec![
                    control_button(
                        Phosphor::PushPin(Weight::Regular),
                        "Show on panel",
                        pin_message,
                    ),
                    mute_button,
                ]
            }
            ToastPanelPin::Pinned => vec![
                control_button(
                    Phosphor::PushPinSlash(Weight::Regular),
                    "Remove from panel",
                    pin_message,
                ),
                mute_button,
            ],
            ToastPanelPin::Unpinnable => vec![mute_button],
        }
    }

    fn button_colors(&self, tone: ActionTone) -> ButtonColors {
        let palette = &self.extended_palette;
        let tone_color = match tone {
            ActionTone::Plain => {
                let control = self.card_surface().control;
                return ButtonColors {
                    fill: control,
                    glyph: control.text,
                };
            }
            ActionTone::Affirmative => palette.success.base,
            ActionTone::Cautious => palette.warning.base,
            ActionTone::Destructive => palette.danger.base,
        };
        if tone_color.color == self.card_surface().start {
            return ButtonColors {
                fill: palette.background.base,
                glyph: tone_color.color,
            };
        }
        ButtonColors {
            fill: tone_color,
            glyph: tone_color.text,
        }
    }

    fn action_button<'view>(
        &self,
        CardButton { glyph, label, tone }: CardButton,
        message: NotificationMessage,
    ) -> Element<'view, NotificationMessage> {
        let font = &self.config.theme.font;
        let spacing = &self.config.theme.spacing;
        let button_height = self.config.desktop_panels.height;
        let outline_width = self.config.theme.line_widths.outlines_and_dividers;
        let colors = self.button_colors(tone);
        let labelled_glyph = Row::new()
            .spacing(spacing.item_gap)
            .align_y(Alignment::Center)
            .push(glyph.view(font.text_size_px, move |_| colors.glyph))
            .push(panel_text(font, label).color(colors.fill.text));
        button(container(labelled_glyph).center(Length::Fill))
            .width(Length::Fill)
            .height(Length::Fixed(button_height))
            .padding([0.0, spacing.surface_inset])
            .style(move |_, status| {
                let corners = pill_corners(button_height);
                button::Style {
                    background: Some(colors.fill.color.into()),
                    text_color: colors.fill.text,
                    border: match status {
                        button::Status::Hovered | button::Status::Pressed => {
                            corners.color(colors.fill.text).width(outline_width)
                        }
                        button::Status::Active | button::Status::Disabled => corners,
                    },
                    ..button::Style::default()
                }
            })
            .on_press(message)
            .into()
    }
}
