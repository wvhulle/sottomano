use sottomano_panel_nodes::{
    group_indicators::group_notices::ShellNotice, group_menus::group_menu_state::GroupMenuMessage,
};
use sottomano_surfaces::indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity};
use sottomano_system_readings::desktop_notifications::spec_categories::NotificationCategory;
use sottomano_toml_config::event_sounds::PowerSounds;

use super::{battery_charge::BATTERY_CHARGE_GLYPH, charger_connection::ChargerConnection};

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
        GroupMenuMessage::expand_group(IndicatorGroupIdentity::sole(IndicatorGroupFamily::Power)),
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
