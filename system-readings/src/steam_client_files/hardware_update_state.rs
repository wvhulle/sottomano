use std::collections::BTreeMap;

use super::steam_log_lines::hardware_update_log_lines::{HardwareUpdateLogLine, SteamHardwareKind};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HardwareUpdateState {
    pending_by_serial: BTreeMap<String, SteamHardwareKind>,
}

impl HardwareUpdateState {
    pub fn absorb(&mut self, line: HardwareUpdateLogLine) {
        match line {
            HardwareUpdateLogLine::CheckStarted => self.pending_by_serial.clear(),
            HardwareUpdateLogLine::UpdateAvailable {
                hardware,
                serial_number,
            } => {
                self.pending_by_serial.insert(serial_number, hardware);
            }
            HardwareUpdateLogLine::UpdateCompleted { serial_number } => {
                self.pending_by_serial.remove(&serial_number);
            }
            HardwareUpdateLogLine::Unrecognised => {}
        }
    }

    #[must_use]
    pub fn pending_update_for(&self, serial_number: &str) -> Option<SteamHardwareKind> {
        self.pending_by_serial
            .iter()
            .find(|(pending_serial, _)| pending_serial.eq_ignore_ascii_case(serial_number))
            .map(|(_, hardware)| *hardware)
    }
}
