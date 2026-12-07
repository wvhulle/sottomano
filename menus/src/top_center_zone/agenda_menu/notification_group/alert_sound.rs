use std::borrow::Cow;

use corredo::{
    popovers::{MenuRow, MenuRowContent},
    press_actions::MouseGesture,
};
use iced::{Alignment, Element, widget::row};
pub use sottomano_surfaces::notification_toasts::toast_preferences::AlertSound;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::hover_card_body::hover_card_source_delivery::HoverCard,
    indicator_group_identity::NodeName,
    notification_toasts::toast_messages::{NotificationMessage, ToastPreferenceMessage},
    shell_theme::{
        engaged_looks::status_glyph, menu_row_metrics::menu_metrics, status_look::StatusLook,
    },
};
use sottomano_toml_config::Config;

use super::NotificationInput;
use crate::{
    group_indicators::{
        node_tree::{
            CardedNode, GestureResponse, IndicatorState, NodeAction, NodeGesture, NodeGestures,
            NodePlace, NodeStateMessage, PanelItem, PanelNode,
        },
        toggle_control::SwitchPosition,
    },
    panel_menus::menu_update::ShellRequest,
};

pub(super) const ALERT_SOUND_NAME: &str = "Notification sound";

impl From<AlertSound> for SwitchPosition {
    fn from(alert_sound: AlertSound) -> Self {
        match alert_sound {
            AlertSound::Audible => SwitchPosition::On,
            AlertSound::Silent => SwitchPosition::Off,
        }
    }
}

pub struct AlertSoundSwitch {
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum AlertSoundMessage {
    Pressed,
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for AlertSoundMessage {
    fn from(message: NodeStateMessage) -> Self {
        AlertSoundMessage::State(message)
    }
}

impl AlertSoundSwitch {}

impl PanelNode for AlertSoundSwitch {
    type Message = AlertSoundMessage;
    type Input<'input> = NotificationInput<'input>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: NotificationInput<'node>,
    ) -> Element<'node, AlertSoundMessage> {
        fn icon_view<'node>(
            config: &Config,
            alert_sound: AlertSound,
        ) -> Element<'node, AlertSoundMessage> {
            let glyph = match alert_sound {
                AlertSound::Audible => Phosphor::Bell(Weight::Regular),
                AlertSound::Silent => Phosphor::BellSlash(Weight::Regular),
            };
            status_glyph(
                glyph.into(),
                StatusLook::from(SwitchPosition::from(alert_sound)),
                config.theme.font.icon_size_px,
            )
        }

        let gestures = self.gestures(config, input);
        let value: Element<'node, AlertSoundMessage> = gestures.power_glyph().view(config);
        match input.place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => gestures
                .menu_row(MenuRow::new(
                    MenuRowContent::new(self.name().to_string())
                        .icon(move |_engagement| icon_view(config, input.alert_sound))
                        .value(value)
                        .toggles(self.state.toggles(config)),
                ))
                .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => PanelItem::new(
                row![icon_view(config, input.alert_sound), value]
                    .spacing(config.theme.spacing.item_gap)
                    .align_y(Alignment::Center)
                    .into(),
            )
            .pressed_by(gestures)
            .view(&self.state, config),
            NodePlace::Handle(_) => value,
        }
    }

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        input: Self::Input<'node>,
    ) -> NodeGestures<'node, AlertSoundMessage> {
        NodeGestures {
            gestures: vec![NodeGesture {
                gesture: MouseGesture::LeftClick,
                does: Cow::Borrowed(match input.alert_sound {
                    AlertSound::Audible => "show notifications silently",
                    AlertSound::Silent => "play a sound with each notification",
                }),
                response: GestureResponse::Switches {
                    position: input.alert_sound.into(),
                    message: AlertSoundMessage::Pressed,
                },
            }],
        }
    }

    fn update(
        &mut self,
        message: AlertSoundMessage,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<AlertSoundMessage> {
        match message {
            AlertSoundMessage::Pressed => NodeAction::Shell(ShellRequest::Notification(
                NotificationMessage::Preference(ToastPreferenceMessage::ToggleAlertSound),
            )),
            AlertSoundMessage::State(message) => self.state.update(message),
        }
    }
}

impl CardedNode for AlertSoundSwitch {
    fn name(&self) -> NodeName {
        NodeName::fixed(ALERT_SOUND_NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: Self::Input<'node>,
    ) -> HoverCard {
        self.gestures(config, input).hover_card(Vec::new())
    }
}
