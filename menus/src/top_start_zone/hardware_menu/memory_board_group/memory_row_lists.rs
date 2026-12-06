use std::collections::BTreeMap;

use sottomano_surfaces::{background_runtime::clock::Clock, indicator_group_identity::NodeName};
use sottomano_toml_config::Config;

use super::{
    MemoryBoardGroup, MemoryBoardMessage,
    memory_slot::{MatchingModuleBank, MemorySlot, SlotBoard, matching_module_banks},
    module_temperature::{ModuleTemperature, module_row_name},
};
use crate::group_indicators::node_tree::{IndicatorState, NodeAction, NodeStateMessage, PanelNode};

fn bank_key(bank: &MatchingModuleBank) -> String {
    bank.slot_locators.join(",")
}

pub(super) fn keyed_rows_update<Row: PanelNode<Message = NodeStateMessage>>(
    rows: &mut BTreeMap<String, Row>,
    keys: &[String],
    message: &NodeStateMessage,
    lift: fn(String, NodeStateMessage) -> MemoryBoardMessage,
    config: &Config,
    clock: Clock,
) -> NodeAction<MemoryBoardMessage> {
    NodeAction::Batch(
        keys.iter()
            .filter_map(|key| {
                let row_node = rows.get_mut(key)?;
                let row_key = key.clone();
                Some(
                    row_node
                        .update(message.clone(), config, clock)
                        .map(move |message| lift(row_key.clone(), message)),
                )
            })
            .collect(),
    )
}

impl MemoryBoardGroup {
    pub(super) fn reconcile_slots(&mut self) {
        let Some(hardware) = self.readings.hardware.get() else {
            return;
        };
        let banks = matching_module_banks(&hardware.memory);
        let first_key = banks.first().map(bank_key);
        let mut previous_slots = std::mem::take(&mut self.memory_slots);
        let names = NodeName::numbered_namesakes(banks.iter().map(MatchingModuleBank::bank_title));
        let group_state = &self.state;
        let stored = &self.stored;
        self.memory_slots = banks
            .into_iter()
            .zip(names)
            .map(|(bank, name)| {
                let key = bank_key(&bank);
                let board = if first_key.as_ref() == Some(&key) {
                    SlotBoard::Described(hardware.machine.clone())
                } else {
                    SlotBoard::Undescribed
                };
                let state = match previous_slots.remove(&key) {
                    Some(slot) => slot.state,
                    None => {
                        let mut fresh_state =
                            IndicatorState::from(group_state.row_key(name.clone()));
                        stored.prepare(&mut fresh_state, &group_state.setting());
                        fresh_state
                    }
                };
                let slot = MemorySlot {
                    name,
                    bank,
                    board,
                    state,
                };
                (key, slot)
            })
            .collect();
    }

    pub(super) fn reconcile_modules(&mut self) {
        let Some(temperatures) = self.readings.module_temperatures.get() else {
            return;
        };
        let mut previous_modules = std::mem::take(&mut self.module_temperatures);
        let group_state = &self.state;
        let stored = &self.stored;
        self.module_temperatures = temperatures
            .modules
            .iter()
            .map(|module| {
                let module_row =
                    previous_modules
                        .remove(&module.bus_address)
                        .unwrap_or_else(|| {
                            let mut fresh_state = IndicatorState::from(
                                group_state.row_key(module_row_name(&module.bus_address)),
                            );
                            stored.prepare(&mut fresh_state, &group_state.setting());
                            ModuleTemperature {
                                bus_address: module.bus_address.clone(),
                                state: fresh_state,
                            }
                        });
                (module.bus_address.clone(), module_row)
            })
            .collect();
    }
}
