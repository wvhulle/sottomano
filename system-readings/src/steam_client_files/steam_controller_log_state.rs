use std::{
    collections::BTreeMap,
    mem,
    path::{Path, PathBuf},
};

use super::steam_log_lines::controller_log_lines::{
    ControllerConnectionState, ControllerLogLine, RadioSignalSample,
};

const VALVE_USB_VENDOR: u16 = 0x28de;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
enum EnumeratedDevice {
    #[default]
    Idle,
    Found,
    Valve,
    ValveAt(PathBuf),
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum PendingSlotReservation {
    #[default]
    NoneEstablishing,
    Establishing(u8),
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum LoggedRadioSignal {
    #[default]
    NotLogged,
    Latest(RadioSignalSample),
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SteamControllerLogState {
    enumerated_device: EnumeratedDevice,
    hidraw_by_device_index: BTreeMap<u8, PathBuf>,
    connected_device_indices: Vec<u8>,
    pending_slot_reservation: PendingSlotReservation,
    xinput_slot_by_device_index: BTreeMap<u8, u8>,
    latest_radio_signal: LoggedRadioSignal,
}

impl SteamControllerLogState {
    pub fn absorb(&mut self, line: ControllerLogLine) {
        match line {
            ControllerLogLine::LocalDeviceFound => self.enumerated_device = EnumeratedDevice::Found,
            ControllerLogLine::DeviceUsbIds { vendor, .. } => {
                self.enumerated_device = if vendor == VALVE_USB_VENDOR
                    && self.enumerated_device == EnumeratedDevice::Found
                {
                    EnumeratedDevice::Valve
                } else {
                    EnumeratedDevice::Idle
                };
            }
            ControllerLogLine::DevicePath(hidraw_node) => {
                if self.enumerated_device == EnumeratedDevice::Valve {
                    self.enumerated_device = EnumeratedDevice::ValveAt(hidraw_node);
                }
            }
            ControllerLogLine::DeviceOpened { device_index } => {
                if let EnumeratedDevice::ValveAt(hidraw_node) =
                    mem::take(&mut self.enumerated_device)
                {
                    self.hidraw_by_device_index
                        .insert(device_index, hidraw_node);
                }
            }
            ControllerLogLine::ConnectionStateChanged {
                device_index,
                state: ControllerConnectionState::WirelessEstablished,
            } => {
                self.pending_slot_reservation = PendingSlotReservation::Establishing(device_index);
                if !self.connected_device_indices.contains(&device_index) {
                    self.connected_device_indices.push(device_index);
                }
            }
            ControllerLogLine::ConnectionStateChanged { device_index, .. } => {
                self.connected_device_indices
                    .retain(|connected| *connected != device_index);
                self.xinput_slot_by_device_index.remove(&device_index);
                if self.connected_device_indices.is_empty() {
                    self.latest_radio_signal = LoggedRadioSignal::NotLogged;
                }
            }
            ControllerLogLine::XInputSlotReserved { slot } => {
                if let PendingSlotReservation::Establishing(device_index) =
                    mem::take(&mut self.pending_slot_reservation)
                {
                    self.xinput_slot_by_device_index.insert(device_index, slot);
                }
            }
            ControllerLogLine::RadioSignal(sample) => {
                self.latest_radio_signal = LoggedRadioSignal::Latest(sample);
            }
            ControllerLogLine::Unrecognised => {}
        }
    }

    #[must_use]
    pub fn xinput_slot_behind(&self, hidraw_node: &Path) -> Option<u8> {
        self.hidraw_by_device_index
            .iter()
            .find(|(_, logged_node)| logged_node.as_path() == hidraw_node)
            .and_then(|(device_index, _)| self.xinput_slot_by_device_index.get(device_index))
            .copied()
    }

    #[must_use]
    pub fn sole_controller_radio_signal(&self) -> Option<RadioSignalSample> {
        match self.connected_device_indices.as_slice() {
            [_] => match self.latest_radio_signal {
                LoggedRadioSignal::Latest(sample) => Some(sample),
                LoggedRadioSignal::NotLogged => None,
            },
            _ => None,
        }
    }
}
