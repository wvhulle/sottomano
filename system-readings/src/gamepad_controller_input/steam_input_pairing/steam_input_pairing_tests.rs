use std::path::PathBuf;

use super::*;
use crate::{
    gamepad_controller_input::steam_dongle_hidraw::{STEAM_VIRTUAL_PAD_PRODUCT, VALVE_USB_VENDOR},
    steam_client_files::{
        steam_log_lines::{LogLineShape, controller_log_lines::ControllerLogLine},
        virtual_gamepad_slots::{SteamVirtualSlot, VirtualSlotControllerType},
    },
};

fn steam_virtual_pad(evdev_slot: usize, xinput_slot: u8) -> ConnectedGamepad {
    ConnectedGamepad {
        slot: evdev_slot,
        name: format!("Microsoft X-Box 360 pad {xinput_slot}"),
        vendor_id: VALVE_USB_VENDOR,
        product_id: STEAM_VIRTUAL_PAD_PRODUCT,
        power: GamepadPower::NoBattery,
        origin: GamepadOrigin::Virtual,
    }
}

fn dongle_slot(interface_number: u8) -> DongleInterface {
    DongleInterface {
        interface_number,
        dongle_serial: "FXB0000000009".to_owned(),
        kernel_device: format!("+hid:0003:28DE:1304.000{interface_number}"),
        hidraw_node: PathBuf::from(format!("/dev/hidraw1{interface_number}")),
    }
}

fn virtual_slot(xinput_slot: u8, controller_type: VirtualSlotControllerType) -> SteamVirtualSlot {
    SteamVirtualSlot {
        slot: xinput_slot,
        physical_name: "Steam Controller".to_owned(),
        physical_vendor: VALVE_USB_VENDOR,
        physical_product: 0x1302,
        controller_type,
        steam_handle: 0xfa00_0000_0001 + u64::from(xinput_slot),
    }
}

fn facts_with(slots: Vec<SteamVirtualSlot>, controller_log_lines: &[&str]) -> SteamControllerFacts {
    let mut facts = SteamControllerFacts {
        virtual_slots: slots,
        ..SteamControllerFacts::default()
    };
    for line in controller_log_lines {
        facts
            .controller_log
            .absorb(ControllerLogLine::from(LogLineShape::from(*line)));
    }
    facts
}

fn latest_roster(events: Vec<RawGamepadEvent>) -> Vec<ConnectedGamepad> {
    events
        .into_iter()
        .rev()
        .find_map(|event| match event {
            RawGamepadEvent::Roster(roster) => Some(roster),
            _ => None,
        })
        .expect("a roster update")
}

#[test]
fn another_controllers_steam_pad_is_never_a_steam_controller() {
    let mut pairing = SteamInputPairing::default();
    pairing.absorb(DeviceSignal::SteamFacts(Box::new(facts_with(
        vec![virtual_slot(0, VirtualSlotControllerType::OtherController)],
        &[],
    ))));
    pairing.absorb(DeviceSignal::Dongle(
        dongle_slot(2),
        DongleSample::Streaming,
    ));
    let roster = latest_roster(
        pairing.absorb(DeviceSignal::Raw(RawGamepadEvent::Roster(vec![
            steam_virtual_pad(18, 0),
        ]))),
    );
    assert_eq!(roster, [steam_virtual_pad(18, 0)]);
}
