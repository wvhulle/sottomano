use sottomano_desktop_sources::desktop_notifications::spec_categories::NotificationCategory;
use sottomano_toml_config::event_sounds::PowerSounds;

use super::{
    PowerInteraction, battery_charge_indicator::BATTERY_CHARGE_GLYPH,
    charger_connection::ChargerConnection,
};
use crate::{
    group_indicators::{
        indicator_group_content::IndicatorGroupExpansionMessage,
        indicator_group_identity::IndicatorGroupFamily,
    },
    notification_toasts::shell_notice::ShellNotice,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ChargerPlug {
    Plugged,
    Unplugged,
    Unknown,
}

impl From<ChargerConnection> for ChargerPlug {
    fn from(connection: ChargerConnection) -> Self {
        match connection {
            ChargerConnection::Charging | ChargerConnection::PluggedIdle => ChargerPlug::Plugged,
            ChargerConnection::Unplugged => ChargerPlug::Unplugged,
            ChargerConnection::Unreported => ChargerPlug::Unknown,
        }
    }
}

fn charger_notice(summary_text: &'static str) -> ShellNotice {
    ShellNotice::new(
        IndicatorGroupFamily::Power,
        BATTERY_CHARGE_GLYPH.into(),
        summary_text,
        NotificationCategory::Device,
        PowerInteraction::Expansion(IndicatorGroupExpansionMessage::Expand),
    )
}

pub(super) fn charger_notices(
    previous: ChargerConnection,
    current: ChargerConnection,
    sounds: &PowerSounds,
) -> Vec<ShellNotice> {
    match (ChargerPlug::from(previous), ChargerPlug::from(current)) {
        (ChargerPlug::Unplugged, ChargerPlug::Plugged) => {
            vec![charger_notice("Charger connected").with_sound(&sounds.plugged)]
        }
        (ChargerPlug::Plugged, ChargerPlug::Unplugged) => {
            vec![charger_notice("Charger disconnected").with_sound(&sounds.unplugged)]
        }
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use sottomano_toml_config::event_sounds::PowerSounds;

    use super::{ChargerConnection, charger_notices};

    fn summaries(previous: ChargerConnection, current: ChargerConnection) -> Vec<&'static str> {
        charger_notices(previous, current, &PowerSounds::default())
            .into_iter()
            .map(|notice| notice.summary_text)
            .collect()
    }

    #[test]
    fn plugging_and_unplugging_each_raise_one_notice() {
        assert_eq!(
            summaries(ChargerConnection::Unplugged, ChargerConnection::Charging),
            ["Charger connected"]
        );
        assert_eq!(
            summaries(ChargerConnection::PluggedIdle, ChargerConnection::Unplugged),
            ["Charger disconnected"]
        );
    }

    #[test]
    fn charging_finishing_or_an_unreported_status_stays_silent() {
        assert!(summaries(ChargerConnection::Charging, ChargerConnection::PluggedIdle).is_empty());
        assert!(summaries(ChargerConnection::Unreported, ChargerConnection::Charging).is_empty());
        assert!(summaries(ChargerConnection::Unplugged, ChargerConnection::Unreported).is_empty());
    }
}
