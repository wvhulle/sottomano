use std::{collections::BTreeMap, sync::Arc, time::Duration};

use gamepad_steer_playstation::SONY_USB_VENDOR;
use gamepad_steer_proxy::{
    connected_controllers::ConnectedControllers,
    connected_gamepads::{
        BatteryCharge, CapacityLevel, ChargePercent, ConnectedGamepad, ControllerIdentity,
        GamepadOrigin, GamepadPower, GamepadTransport, InputRoute, PhysicalGamepadLink,
        STEAM_CONTROLLER_NAME, STEAM_VIRTUAL_PAD_PRODUCT, UsbCableState, VALVE_USB_VENDOR,
    },
    gamepad_bindings::GamepadBindingsConfig,
    player_indicators::{LitPlayer, PlayerIndicator},
    report_timing::{DeviceClock, ReportTiming, SentReports},
    steam_input_facts::{
        FirmwareStatus, PairingEvidence, RadioReading, RadioSignalSample, SignalPower,
        SteamInputFacts,
    },
    usb_device_ids::UsbProductId,
};
use sottomano_panel_menus::panel_menus::menu_routing::PanelMenusMessage;
use sottomano_panel_nodes::group_menus::group_menu_state::GroupMenuTopic;
use sottomano_surfaces::{
    background_runtime::clock::Clock, indicator_group_identity::IndicatorGroupFamily,
};
use sottomano_toml_config::{Config, screen_edges::Position};
use sottomano_top_end_zone::{
    TopEndMessage,
    gaming_menu::{
        gamepad_group::{GamepadMessage, SteerPropertyReading},
        menu_routing::GamingMenuMessage,
    },
};
use uom::si::{
    f64::{Frequency, Ratio},
    frequency::hertz,
    ratio::percent,
};

use crate::showcased_group::{MenuSeed, ShowcasedGroup};

pub const DUALSENSE_SLOT: usize = 31;
const SECOND_DUALSENSE_SLOT: usize = 258;
const STEAM_VIRTUAL_SLOT: usize = 261;
const STEAM_CONTROLLER_SLOT: usize = 18;

fn battery_charge(level_percent: u8, capacity_level: CapacityLevel) -> BatteryCharge {
    BatteryCharge {
        percent: ChargePercent::from(level_percent),
        capacity_level,
    }
}

fn dualsense(
    slot: usize,
    hardware_address: &str,
    alias: &str,
    player_number: u8,
    power: GamepadPower,
) -> ConnectedGamepad {
    ConnectedGamepad {
        slot,
        name: "DualSense Wireless Controller".to_owned(),
        vendor_id: SONY_USB_VENDOR,
        product_id: UsbProductId::known(0x0ce6),
        power,
        origin: GamepadOrigin::Physical(PhysicalGamepadLink {
            kernel_device: format!("+hid:0005:054C:0CE6.{slot:04X}"),
            transport: GamepadTransport::Bluetooth {
                usb_cable: UsbCableState::Absent,
            },
            identity: ControllerIdentity::Addressed {
                hardware_address: hardware_address.to_owned(),
                alias: alias.to_owned(),
            },
            player_indicator: PlayerIndicator::Lit(LitPlayer {
                number: player_number,
                leds_lit: (1..=5)
                    .map(|position| match player_number {
                        1 => position == 3,
                        _ => position == 2 || position == 4,
                    })
                    .collect(),
            }),
            input_route: InputRoute::Kernel,
        }),
    }
}

fn steam_controller_through_steam_input() -> ConnectedGamepad {
    ConnectedGamepad {
        slot: STEAM_CONTROLLER_SLOT,
        name: STEAM_CONTROLLER_NAME.to_owned(),
        vendor_id: VALVE_USB_VENDOR,
        product_id: STEAM_VIRTUAL_PAD_PRODUCT,
        power: GamepadPower::Discharging(battery_charge(63, CapacityLevel::Unreported)),
        origin: GamepadOrigin::Physical(PhysicalGamepadLink {
            kernel_device: "+hid:0003:28DE:1304.000B".to_owned(),
            transport: GamepadTransport::SteamDongle,
            identity: ControllerIdentity::Addressed {
                hardware_address: "FXB99634004CA/input2".to_owned(),
                alias: STEAM_CONTROLLER_NAME.to_owned(),
            },
            player_indicator: PlayerIndicator::Unlit,
            input_route: InputRoute::SteamInput(SteamInputFacts {
                pairing: PairingEvidence::SteamControllerLog,
                radio: RadioReading::Measured(RadioSignalSample {
                    signal_power: SignalPower::from(-52),
                    channel: 76,
                }),
                controller_firmware: FirmwareStatus::Current,
                dongle_firmware: FirmwareStatus::UpdatePending,
            }),
        }),
    }
}

#[must_use]
pub fn seed(_clock: Clock) -> MenuSeed {
    let gamepads = vec![
        dualsense(
            DUALSENSE_SLOT,
            "d4:2f:4b:69:6b:2f",
            "Blue DualSense Wireless Controller",
            1,
            GamepadPower::Discharging(battery_charge(72, CapacityLevel::Normal)),
        ),
        dualsense(
            SECOND_DUALSENSE_SLOT,
            "d4:2f:4b:ae:2f:50",
            "Red DualSense Wireless Controller",
            2,
            GamepadPower::Charging(battery_charge(40, CapacityLevel::Normal)),
        ),
        steam_controller_through_steam_input(),
        ConnectedGamepad {
            slot: STEAM_VIRTUAL_SLOT,
            name: "Microsoft X-Box 360 pad 1".to_owned(),
            vendor_id: VALVE_USB_VENDOR,
            product_id: STEAM_VIRTUAL_PAD_PRODUCT,
            power: GamepadPower::NoBattery,
            origin: GamepadOrigin::Virtual,
        },
    ];
    let controllers = ConnectedControllers {
        gamepads,
        report_timings: BTreeMap::from([
            (
                DUALSENSE_SLOT,
                ReportTiming {
                    arrival_rate: Frequency::new::<hertz>(250.0),
                    stalls: 0,
                    longest_gap: Duration::from_millis(4),
                    device_clock: DeviceClock::Present(SentReports {
                        sent_rate: Frequency::new::<hertz>(250.0),
                        lost_share: Ratio::new::<percent>(0.0),
                        most_delayed: Duration::from_millis(1),
                    }),
                },
            ),
            (
                SECOND_DUALSENSE_SLOT,
                ReportTiming {
                    arrival_rate: Frequency::new::<hertz>(465.0),
                    stalls: 22,
                    longest_gap: Duration::from_millis(27),
                    device_clock: DeviceClock::Present(SentReports {
                        sent_rate: Frequency::new::<hertz>(790.0),
                        lost_share: Ratio::new::<percent>(41.0),
                        most_delayed: Duration::from_millis(24),
                    }),
                },
            ),
        ]),
        ..ConnectedControllers::default()
    };
    let messages = [
        GamepadMessage::SteerProperty(SteerPropertyReading::Bindings(Box::new(Ok(Arc::new(
            GamepadBindingsConfig::default(),
        ))))),
        GamepadMessage::SteerProperty(SteerPropertyReading::Controllers(Box::new(Ok(Arc::new(
            controllers,
        ))))),
    ];
    MenuSeed {
        topic: GroupMenuTopic::Gaming,
        position: Position::Top,
        families: vec![IndicatorGroupFamily::Gamepad],
        messages: messages
            .into_iter()
            .map(|message| {
                PanelMenusMessage::TopEnd(TopEndMessage::Gaming(GamingMenuMessage::Gamepad(
                    message,
                )))
            })
            .collect(),
    }
}

pub fn group(config: &Config, clock: Clock) -> ShowcasedGroup {
    ShowcasedGroup::seeded(seed(clock), config, clock)
}
