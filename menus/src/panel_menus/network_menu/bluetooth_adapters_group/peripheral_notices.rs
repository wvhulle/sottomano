use maud::html;
use sottomano_surfaces::{
    glyph_icons::phosphor::{Phosphor, Weight},
    indicator_group_identity::IndicatorGroupFamily,
    notification_toasts::membership_changes::{MemberBaseline, membership_changes},
};
use sottomano_system_readings::{
    desktop_notifications::spec_categories::NotificationCategory,
    network_connectivity::bluez_bluetooth::{AdapterPower, Bluetooth},
};
use sottomano_toml_config::event_sounds::PresenceSounds;

use super::BluetoothInteraction;
use crate::{
    group_indicators::{
        group_notices::ShellNotice, indicator_group_content::IndicatorGroupExpansionMessage,
        indicator_group_interaction::IndicatorGroupInteraction,
    },
    panel_menus::network_menu::menu_routing::NetworkMenuInteraction,
};

#[derive(Debug, Clone)]
pub(super) struct ConnectedPeripheral {
    controller_name: String,
    address: String,
    name: String,
}

pub(super) fn connected_peripherals(bluetooth: &Bluetooth) -> Vec<ConnectedPeripheral> {
    bluetooth
        .adapters
        .iter()
        .flat_map(|adapter| {
            let connected = match &adapter.power {
                AdapterPower::On(powered) => powered.connected.as_slice(),
                AdapterPower::Off | AdapterPower::SwitchingOn | AdapterPower::SwitchingOff => &[],
            };
            connected.iter().map(|device| ConnectedPeripheral {
                controller_name: adapter.controller_name.clone(),
                address: device.address.clone(),
                name: device.name.clone(),
            })
        })
        .collect()
}

fn peripheral_notice(
    peripheral: &ConnectedPeripheral,
    summary_text: &'static str,
    category: NotificationCategory,
) -> ShellNotice {
    ShellNotice::new(
        IndicatorGroupFamily::BluetoothAdapters,
        Phosphor::BluetoothConnected(Weight::Regular).into(),
        summary_text,
        category,
        IndicatorGroupInteraction::from(NetworkMenuInteraction::BluetoothAdapters(
            BluetoothInteraction::Expansion {
                controller_name: peripheral.controller_name.clone(),
                expansion: IndicatorGroupExpansionMessage::Expand,
            },
        )),
    )
    .with_body(html! { (peripheral.name) })
}

pub(super) fn peripheral_notices(
    baseline: &MemberBaseline<ConnectedPeripheral>,
    current: &[ConnectedPeripheral],
    sounds: &PresenceSounds,
) -> Vec<ShellNotice> {
    let changes = membership_changes(baseline, current, |peripheral| peripheral.address.clone());
    let connected = changes.appeared.iter().map(|peripheral| {
        peripheral_notice(
            peripheral,
            "Bluetooth device connected",
            NotificationCategory::DeviceAdded,
        )
        .with_sound(&sounds.appeared)
    });
    let disconnected = changes.disappeared.iter().map(|peripheral| {
        peripheral_notice(
            peripheral,
            "Bluetooth device disconnected",
            NotificationCategory::DeviceRemoved,
        )
        .with_sound(&sounds.disappeared)
    });
    connected.chain(disconnected).collect()
}
