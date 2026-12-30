use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{popovers::ControlledValue, press_actions::PressAction};
use iced::Element;
use sottomano_panel_nodes::group_indicators::{
    node_tree::{
        ChildState, GestureResponse, IndicatorNode, NodeGestures, PowerGlyph, PressStates,
        SectionNode,
        panel_node::PanelNode,
        press_states::{PressOffer, SwitchPressTexts},
    },
    toggle_control::SwitchPosition,
};
pub use sottomano_surfaces::notification_toasts::toast_preferences::AlertSound;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    shell_theme::{engaged_looks::status_glyph, status_look::StatusLook},
};
use sottomano_toml_config::Config;

use super::{NotificationGroup, NotificationIndicatorMessage, NotificationInput};

pub struct AlertSoundSwitch {
    pub state: ChildState,
    pub sections: BTreeMap<AlertSoundSwitchSection, SectionNode<AlertSoundSwitch>>,
    pub press_states: PressStates<AlertSoundSwitch, SwitchPosition>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AlertSoundSwitchSection {}

impl Default for AlertSoundSwitch {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::from([]),
            press_states: PressStates::<AlertSoundSwitch, SwitchPosition>::switched(
                |_node, input| PressOffer::Offered(SwitchPosition::from(input.status.alert_sound)),
                SwitchPressTexts {
                    turns_on: "play a sound with each notification",
                    turns_off: "show notifications silently",
                },
                |_node, position, _input, _config| GestureResponse::Switches {
                    position,
                    message: NotificationIndicatorMessage::AlertSoundPressed,
                },
            ),
        }
    }
}

impl Display for AlertSoundSwitch {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("Notification sound")
    }
}

impl Index<AlertSoundSwitchSection> for AlertSoundSwitch {
    type Output = SectionNode<AlertSoundSwitch>;

    fn index(&self, section: AlertSoundSwitchSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for AlertSoundSwitch {
    type ChildKey = AlertSoundSwitchSection;
    type Child = SectionNode<AlertSoundSwitch>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = NotificationInput<'parent>;
    type Message = NotificationIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = AlertSoundSwitchSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<NotificationGroup> for AlertSoundSwitch {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::Bell(Weight::Regular).into()
    }

    fn icon<'node>(
        &'node self,
        input: NotificationInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, NotificationIndicatorMessage> {
        let glyph = match input.status.alert_sound {
            AlertSound::Audible => self.node_glyph(),
            AlertSound::Silent => Phosphor::BellSlash(Weight::Regular).into(),
        };
        status_glyph(
            glyph,
            StatusLook::from(SwitchPosition::from(input.status.alert_sound)),
            config.theme.font.icon_size_px,
        )
    }

    fn value<'node>(
        &'node self,
        input: NotificationInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, NotificationIndicatorMessage> {
        ControlledValue::Uncontrolled(
            PowerGlyph::Switch(SwitchPosition::from(input.status.alert_sound)).view(config),
        )
    }

    fn gestures<'node>(
        &'node self,
        input: NotificationInput<'node>,
        config: &'node Config,
    ) -> NodeGestures<'node, NotificationIndicatorMessage> {
        self.press_states.offered(self, input, config)
    }

    fn press_actions(&self) -> Vec<PressAction> {
        self.press_states.press_actions()
    }
}
