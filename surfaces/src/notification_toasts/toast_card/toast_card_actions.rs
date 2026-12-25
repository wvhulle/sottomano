use corredo::theming::thin_outline;
use iced::{
    Alignment, Border, Element, Length,
    widget::{Row, button, mouse_area, text_input},
};
use sottomano_system_readings::desktop_notifications::notification_data::ActionButtonTone;

use super::ToastCard;
use crate::{
    notification_toasts::{
        ongoing_toast::{ToastIndicatorControls, ToastPanelPin},
        toast_lifecycle::ToastKind,
        toast_messages::{
            NotificationMessage, ReplyMessage, ToastActivationMessage, ToastLifecycleMessage,
        },
    },
    shell_theme::themed_text::{panel_text, resolved_font_faces},
};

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
                self.action_button(
                    action.label.clone(),
                    NotificationMessage::Activation(ToastActivationMessage::ActionClicked {
                        id: id.clone(),
                        key: action.key.clone(),
                    }),
                    action.tone,
                )
            });
        let file_buttons = self
            .notif
            .icons
            .previewed_file()
            .map(|_| {
                [
                    self.action_button(
                        "Open".to_owned(),
                        NotificationMessage::Lifecycle(ToastLifecycleMessage::OpenFile(id.clone())),
                        ActionButtonTone::Affirmative,
                    ),
                    self.action_button(
                        "Copy path".to_owned(),
                        NotificationMessage::Lifecycle(ToastLifecycleMessage::CopyFilePath(
                            id.clone(),
                        )),
                        ActionButtonTone::Affirmative,
                    ),
                ]
            })
            .into_iter()
            .flatten();
        app_buttons
            .chain(file_buttons)
            .chain(self.indicator_control_buttons())
            .collect()
    }

    pub(super) fn reply_row<'view>(
        &self,
        placeholder: &str,
        submit: String,
    ) -> Element<'view, NotificationMessage> {
        let id = self.notif.id.clone();
        let font = &self.config.theme.font;
        let radius = self.panel_appearance.frame.corner_radius();
        let outline_width = self.config.theme.line_widths.outlines_and_dividers;
        let reply = move |message| {
            NotificationMessage::Lifecycle(ToastLifecycleMessage::Reply {
                id: id.clone(),
                message,
            })
        };
        let edited = reply.clone();
        let background = self.extended_palette.background;
        let secondary_text = self.extended_palette.secondary.base.color;
        let field = text_input(placeholder, &self.notif.reply_draft)
            .font(resolved_font_faces(font).regular)
            .size(font.text_size_px)
            .padding([
                self.config.theme.spacing.item_gap,
                self.config.theme.spacing.group_gap,
            ])
            .on_input(move |draft| edited(ReplyMessage::Edited(draft)))
            .on_submit(reply(ReplyMessage::Submitted))
            .style(move |_, _| text_input::Style {
                background: background.base.color.into(),
                border: thin_outline(background.strong.color, outline_width).rounded(radius),
                icon: background.base.text,
                placeholder: secondary_text,
                value: background.base.text,
                selection: background.strong.color,
            });
        let row = Row::new()
            .spacing(self.config.theme.spacing.item_gap)
            .align_y(Alignment::Center)
            .push(field)
            .push(self.action_button(
                submit,
                reply(ReplyMessage::Submitted),
                ActionButtonTone::Affirmative,
            ));
        mouse_area(row)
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
        let control_button = |label: &str, message| {
            self.action_button(
                label.to_owned(),
                NotificationMessage::Lifecycle(message),
                ActionButtonTone::Plain,
            )
        };
        let mute_button = control_button(
            "Mute alerts",
            ToastLifecycleMessage::MuteIndicator(indicator.clone()),
        );
        let pin_message = ToastLifecycleMessage::TogglePanelPin(indicator.clone());
        match panel_pin {
            ToastPanelPin::Unpinned => {
                vec![control_button("Show on panel", pin_message), mute_button]
            }
            ToastPanelPin::Pinned => vec![
                control_button("Remove from panel", pin_message),
                mute_button,
            ],
            ToastPanelPin::Unpinnable => vec![mute_button],
        }
    }

    fn action_button<'view>(
        &self,
        label: String,
        message: NotificationMessage,
        tone: ActionButtonTone,
    ) -> Element<'view, NotificationMessage> {
        let font = &self.config.theme.font;
        let frame = self.panel_appearance.frame;
        let outline_width = self.config.theme.line_widths.outlines_and_dividers;
        let label_color = match tone {
            ActionButtonTone::Plain => self.extended_palette.primary.base.color,
            ActionButtonTone::Affirmative => self.extended_palette.success.base.color,
            ActionButtonTone::Cautious => self.extended_palette.warning.base.color,
            ActionButtonTone::Destructive => self.extended_palette.danger.base.color,
        };
        button(
            panel_text(font, label)
                .color(label_color)
                .height(Length::Fill)
                .align_y(Alignment::Center),
        )
        .height(Length::Fixed(self.config.desktop_panels.height))
        .padding([
            0.0,
            self.config.theme.spacing.item_gap + self.panel_appearance.frame_corner_inset(),
        ])
        .style(move |theme, status| {
            let resting_outline = frame.outline_border(theme, outline_width);
            let outline = match status {
                button::Status::Hovered | button::Status::Pressed => Border {
                    color: label_color,
                    ..resting_outline
                },
                button::Status::Active | button::Status::Disabled => resting_outline,
            };
            button::Style {
                background: Some(frame.fill_color(theme).into()),
                text_color: label_color,
                border: Border {
                    radius: frame.corner_radius(),
                    ..outline
                },
                ..button::Style::default()
            }
        })
        .on_press(message)
        .into()
    }
}
