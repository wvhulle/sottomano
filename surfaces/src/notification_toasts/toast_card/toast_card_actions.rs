use std::path::Path;

use corredo::theming::thin_outline;
use iced::{
    Alignment, Border, Element, Length,
    widget::{Row, button, mouse_area, text_input},
};
use sottomano_system_readings::desktop_notifications::notification_data::NotifAction;
use sottomano_toml_config::severity::Severity;

use super::{ToastCard, family_shades};
use crate::{
    notification_toasts::toast_messages::{
        NotificationMessage, ReplyMessage, ToastActivationMessage, ToastLifecycleMessage,
    },
    shell_theme::themed_text::{panel_text, resolved_font_faces},
};

impl<Routed> ToastCard<'_, Routed> {
    pub(super) fn actions_row<'view>(
        &self,
        button_actions: &[&NotifAction],
        previewed_file: Option<&Path>,
    ) -> Row<'view, NotificationMessage> {
        let id = self.notif.data.id;
        let app_buttons = button_actions.iter().map(|action| {
            self.action_button(
                action.label.clone(),
                NotificationMessage::Activation(ToastActivationMessage::ActionClicked {
                    id,
                    key: action.key.clone(),
                }),
                action.severity,
            )
        });
        let file_buttons = previewed_file
            .map(|_| {
                [
                    self.action_button(
                        "Open".to_owned(),
                        NotificationMessage::Lifecycle(ToastLifecycleMessage::OpenFile(id)),
                        Severity::Good,
                    ),
                    self.action_button(
                        "Copy path".to_owned(),
                        NotificationMessage::Lifecycle(ToastLifecycleMessage::CopyFilePath(id)),
                        Severity::Good,
                    ),
                ]
            })
            .into_iter()
            .flatten();
        Row::with_children(app_buttons.chain(file_buttons))
            .spacing(self.config.theme.spacing.item_gap)
            .align_y(Alignment::Center)
    }

    pub(super) fn reply_row<'view>(
        &self,
        placeholder: &str,
        submit: String,
    ) -> Element<'view, NotificationMessage> {
        let id = self.notif.data.id;
        let font = &self.config.theme.font;
        let radius = self.panel_appearance.frame.corner_radius();
        let outline_width = self.config.theme.line_widths.outlines_and_dividers;
        let reply = move |message| {
            NotificationMessage::Lifecycle(ToastLifecycleMessage::Reply { id, message })
        };
        let background = self.theme.extended_palette().background;
        let secondary_text = self.theme.extended_palette().secondary.base.color;
        let field = text_input(placeholder, &self.notif.reply_draft)
            .font(resolved_font_faces(font).regular)
            .size(font.text_size_px)
            .padding([
                self.config.theme.spacing.item_gap,
                self.config.theme.spacing.group_gap,
            ])
            .on_input(move |draft| reply(ReplyMessage::Edited(draft)))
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
            .push(self.action_button(submit, reply(ReplyMessage::Submitted), Severity::Good));
        mouse_area(row)
            .on_enter(reply(ReplyMessage::PointerEntered))
            .on_exit(reply(ReplyMessage::PointerLeft))
            .into()
    }

    fn action_button<'view>(
        &self,
        label: String,
        message: NotificationMessage,
        severity: Severity,
    ) -> Element<'view, NotificationMessage> {
        let font = &self.config.theme.font;
        let frame = self.panel_appearance.frame;
        let outline_width = self.config.theme.line_widths.outlines_and_dividers;
        let label_color = family_shades(self.theme.extended_palette(), severity)
            .base
            .color;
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
