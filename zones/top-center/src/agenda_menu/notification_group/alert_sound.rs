use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
};

use corredo::popovers::ControlledValue;
use iced::Element;
use sottomano_panel_nodes::group_indicators::{
    node_tree::{
        GestureResponse, IndexedIndicator, IndicatorNode, IndicatorState, PowerGlyph, PressStates,
        press_states::{PressOffer, SwitchPressTexts},
    },
    toggle_control::SwitchPosition,
};
pub use sottomano_surfaces::notification_toasts::toast_preferences::AlertSound;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    shell_theme::{engaged_looks::status_glyph, status_look::StatusLook},
};
use sottomano_toml_config::Config;

use super::{NotificationGroup, NotificationIndicatorMessage, NotificationInput};

pub struct AlertSoundSwitch;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AlertSoundSwitchSection {}

#[must_use]
pub fn alert_sound_indicator()
-> IndexedIndicator<AlertSoundSwitch, AlertSoundSwitchSection, SwitchPosition> {
    IndexedIndicator {
        node: AlertSoundSwitch,
        sections: BTreeMap::from([]),
        press_states: PressStates::<AlertSoundSwitch, SwitchPosition>::switched(
            |_node, input| PressOffer::Offered(SwitchPosition::from(input.alert_sound)),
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

impl Display for AlertSoundSwitch {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("Notification sound")
    }
}

impl IndicatorNode for AlertSoundSwitch {
    type Group = NotificationGroup;

    fn icon<'node>(
        &'node self,
        input: NotificationInput<'node>,
        _state: &IndicatorState,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, NotificationIndicatorMessage> {
        let glyph = match input.alert_sound {
            AlertSound::Audible => Phosphor::Bell(Weight::Regular),
            AlertSound::Silent => Phosphor::BellSlash(Weight::Regular),
        };
        status_glyph(
            glyph.into(),
            StatusLook::from(SwitchPosition::from(input.alert_sound)),
            config.theme.font.icon_size_px,
        )
    }

    fn value<'node>(
        &'node self,
        input: NotificationInput<'node>,
        _state: &IndicatorState,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, NotificationIndicatorMessage> {
        ControlledValue::Uncontrolled(
            PowerGlyph::Switch(SwitchPosition::from(input.alert_sound)).view(config),
        )
    }
}
