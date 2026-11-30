use sottomano_surfaces::glyph_icons::phosphor::{Phosphor, Weight};
pub use sottomano_surfaces::notification_toasts::toast_preferences::AlertSound;

use super::{NotificationGroup, NotificationGroupMessage};
use crate::group_indicators::{
    group_indicator::GroupIndicator,
    toggle_control::{IconToggle, SwitchPosition, SwitchPresses},
};

impl From<AlertSound> for SwitchPosition {
    fn from(alert_sound: AlertSound) -> Self {
        match alert_sound {
            AlertSound::Audible => SwitchPosition::On,
            AlertSound::Silent => SwitchPosition::Off,
        }
    }
}

fn sound_toggle(alert_sound: AlertSound) -> IconToggle {
    IconToggle::new(
        "Notification sound",
        match alert_sound {
            AlertSound::Audible => Phosphor::Bell(Weight::Regular),
            AlertSound::Silent => Phosphor::BellSlash(Weight::Regular),
        },
        alert_sound,
        SwitchPresses {
            turning_on: "play a sound with each notification",
            turning_off: "show notifications silently",
        },
    )
}

impl NotificationGroup {
    pub(super) fn alert_sound_row(&self) -> GroupIndicator<'_> {
        GroupIndicator::toggle(
            sound_toggle(self.alert_sound),
            NotificationGroupMessage::ToggleSound,
        )
    }
}
