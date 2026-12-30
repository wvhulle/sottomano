use corredo::theming::thin_outline;
use iced::{
    Alignment, Border, Element, Length,
    widget::{Row, button, mouse_area, text_input},
};
use sottomano_system_readings::desktop_notifications::notification_data::ActionButtonTone;

use super::ToastCard;
use crate::{
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    notification_toasts::{
        ongoing_toast::{ToastIndicatorControls, ToastPanelPin},
        toast_lifecycle::ToastKind,
        toast_messages::{
            NotificationMessage, ReplyMessage, ToastActivationMessage, ToastLifecycleMessage,
        },
    },
    shell_theme::themed_text::{panel_text, resolved_font_faces},
};

enum ActionButtonContent {
    Labelled(String),
    GlyphLabelled { glyph: IconGlyph, label: String },
}

impl ActionButtonContent {
    fn glyph_labelled(phosphor: Phosphor, label: &str) -> Self {
        Self::GlyphLabelled {
            glyph: IconGlyph::from(phosphor),
            label: label.to_owned(),
        }
    }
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
                let routed_glyph = self
                    .notif
                    .routed_actions
                    .iter()
                    .find(|routed_action| routed_action.key == action.key)
                    .map(|routed_action| routed_action.glyph);
                let known_glyph = match action.key.as_str() {
                    "open" => Some(Phosphor::ArrowSquareOut(Weight::Regular)),
                    "show-in-folder" => Some(Phosphor::FolderOpen(Weight::Regular)),
                    "retry" => Some(Phosphor::ArrowClockwise(Weight::Regular)),
                    "cancel" => Some(Phosphor::X(Weight::Regular)),
                    _ => None,
                };
                self.action_button(
                    match routed_glyph.or(known_glyph.map(IconGlyph::from)) {
                        Some(glyph) => ActionButtonContent::GlyphLabelled {
                            glyph,
                            label: action.label.clone(),
                        },
                        None => ActionButtonContent::Labelled(action.label.clone()),
                    },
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
                        ActionButtonContent::glyph_labelled(
                            Phosphor::ArrowSquareOut(Weight::Regular),
                            "Open",
                        ),
                        NotificationMessage::Lifecycle(ToastLifecycleMessage::OpenFile(id.clone())),
                        ActionButtonTone::Affirmative,
                    ),
                    self.action_button(
                        ActionButtonContent::glyph_labelled(
                            Phosphor::Copy(Weight::Regular),
                            "Copy path",
                        ),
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
                ActionButtonContent::GlyphLabelled {
                    glyph: IconGlyph::from(Phosphor::PaperPlaneRight(Weight::Regular)),
                    label: submit,
                },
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
        let control_button = |phosphor: Phosphor, label: &str, message| {
            self.action_button(
                ActionButtonContent::glyph_labelled(phosphor, label),
                NotificationMessage::Lifecycle(message),
                ActionButtonTone::Plain,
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

    fn action_button<'view>(
        &self,
        content: ActionButtonContent,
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
        let label_text = |label: String| {
            panel_text(font, label)
                .color(label_color)
                .height(Length::Fill)
                .align_y(Alignment::Center)
        };
        let button_content: Element<'view, NotificationMessage> = match content {
            ActionButtonContent::Labelled(label) => label_text(label).into(),
            ActionButtonContent::GlyphLabelled { glyph, label } => Row::new()
                .spacing(self.config.theme.spacing.item_gap)
                .align_y(Alignment::Center)
                .push(glyph.view(font.text_size_px, move |_| label_color))
                .push(label_text(label))
                .into(),
        };
        button(button_content)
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
