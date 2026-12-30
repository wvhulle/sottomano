use sottomano_panel_nodes::{
    group_indicators::group_notices::ShellNotice, group_menus::group_menu_state::GroupMenuMessage,
};
use sottomano_surfaces::{
    glyph_icons::phosphor::{Phosphor, Weight},
    indicator_group_key::IndicatorGroupFamily,
    menu_handles::menu_group_keys::HardwareGroupKey,
};
use sottomano_toml_config::{
    event_sounds::PowerSounds, notification_categories::NotificationCategory,
};

use super::charger_connection::ChargerConnection;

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
        Phosphor::BatteryFull(Weight::Regular).into(),
        summary_text,
        NotificationCategory::Device,
        GroupMenuMessage::expand_group(HardwareGroupKey::Power.into()),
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
