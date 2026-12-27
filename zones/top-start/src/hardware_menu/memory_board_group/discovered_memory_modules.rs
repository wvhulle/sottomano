use std::iter;

use sottomano_surfaces::{
    hover_cards::latest_source_value::LatestSourceValue, indicator_group_key::NodeName,
    indicator_keys::memory_indicators::MemoryIndicatorKey,
};
use sottomano_system_readings::host_machine_identity::udev_hardware_identity::HostHardwareSource;

use super::{
    MemoryBoardGroup,
    memory_slot::{
        MatchingModuleBank, MemorySlot, SlotBoard, matching_module_banks, memory_slot_indicator,
    },
    module_temperature::module_temperature_indicator,
};

impl MemoryBoardGroup {
    pub(super) fn reconcile_slots(&mut self, hardware: &LatestSourceValue<HostHardwareSource>) {
        let Some(hardware) = hardware.get() else {
            return;
        };
        let banks = matching_module_banks(&hardware.memory);
        let names = NodeName::numbered_namesakes(banks.iter().map(MatchingModuleBank::bank_title));
        self.indicators.entries.retain(|key, _entry| match key {
            MemoryIndicatorKey::MemorySlot { bank_title } => {
                names.iter().any(|name| name.to_string() == *bank_title)
            }
            _ => true,
        });
        let described_board = Some(SlotBoard::Described(hardware.machine.clone()));
        let boards = described_board
            .into_iter()
            .chain(iter::repeat_with(|| SlotBoard::Undescribed));
        banks
            .into_iter()
            .zip(names)
            .zip(boards)
            .for_each(|((bank, name), board)| {
                self.indicators.renew_quiet(
                    &self.state,
                    MemoryIndicatorKey::MemorySlot {
                        bank_title: name.to_string(),
                    },
                    memory_slot_indicator(MemorySlot { name, bank, board }),
                );
            });
    }

    pub(super) fn reconcile_modules(&mut self) {
        let Some(temperatures) = self.module_temperatures.get() else {
            return;
        };
        self.indicators.entries.retain(|key, _entry| match key {
            MemoryIndicatorKey::ModuleTemperature { bus_address } => temperatures
                .modules
                .iter()
                .any(|module| module.bus_address == *bus_address),
            _ => true,
        });
        temperatures.modules.iter().for_each(|module| {
            self.indicators.renew_quiet(
                &self.state,
                MemoryIndicatorKey::ModuleTemperature {
                    bus_address: module.bus_address.clone(),
                },
                module_temperature_indicator(module.bus_address.clone()),
            );
        });
    }
}
