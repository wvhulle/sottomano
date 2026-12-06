use bytesize::ByteSize;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::NodeName,
    localized_text::{
        localized_quantities::{DisplayUnit, Quantity},
        localized_time::LocalizedTimeFormat,
    },
};
use sottomano_system_readings::host_machine_identity::{
    fwupd_firmware_upgrades::FirmwareReleaseDate,
    hostname1_os_identity::MachineInfo,
    udev_hardware_identity::{
        HardwareText, HostHardware, MemoryModule, MemorySlotModule, MemoryTransferRate,
    },
};
use sottomano_toml_config::Config;

use super::{MemoryBoardGroup, MemoryBoardInteraction, MemoryBoardMessage};
use crate::group_indicators::{
    indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutLabel},
    panel_node::{Held, Indicator, PanelNode},
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatchingModuleBank {
    pub slot_locators: Vec<String>,
    pub module: MemoryModule,
}

impl MatchingModuleBank {
    fn bank_title(&self) -> String {
        match self.slot_locators.as_slice() {
            [single_locator] => single_locator.clone(),
            _ => match &self.module.kind {
                HardwareText::Reported(kind) => kind.clone(),
                HardwareText::Unreported => "Memory".to_owned(),
            },
        }
    }

    fn total_size(&self) -> ByteSize {
        let module_count =
            u64::try_from(self.slot_locators.len()).expect("a machine has fewer than 2^64 slots");
        ByteSize::b(self.module.size.as_u64() * module_count)
    }
}

pub fn matching_module_banks(slots: &[MemorySlotModule]) -> Vec<MatchingModuleBank> {
    slots.iter().fold(Vec::new(), |mut banks, slot| {
        match banks
            .iter_mut()
            .find(|bank: &&mut MatchingModuleBank| bank.module == slot.module)
        {
            Some(matching_bank) => matching_bank.slot_locators.push(slot.locator.clone()),
            None => banks.push(MatchingModuleBank {
                slot_locators: vec![slot.locator.clone()],
                module: slot.module.clone(),
            }),
        }
        banks
    })
}

#[derive(Clone)]
pub struct MemorySlotIndicator {
    pub matching_module_bank: MatchingModuleBank,
    pub machine: MachineInfo,
}

impl MemorySlotIndicator {
    fn board_section(&self) -> Option<Section> {
        let machine = &self.machine;
        if machine.hardware_vendor == HardwareText::Unreported
            && machine.hardware_model == HardwareText::Unreported
        {
            return None;
        }
        let mut board_entries = Vec::new();
        if let HardwareText::Reported(hardware_vendor) = &machine.hardware_vendor {
            board_entries.push(LabeledValue::new("Vendor", hardware_vendor.clone()));
        }
        if let HardwareText::Reported(hardware_model) = &machine.hardware_model {
            board_entries.push(LabeledValue::new("Model", hardware_model.clone()));
        }
        let firmware_words: Vec<&str> = [&machine.firmware_vendor, &machine.firmware_version]
            .into_iter()
            .filter_map(|firmware_text| match firmware_text {
                HardwareText::Reported(text) => Some(text.as_str()),
                HardwareText::Unreported => None,
            })
            .collect();
        if !firmware_words.is_empty() {
            board_entries.push(LabeledValue::new("Firmware", firmware_words.join(" ")));
        }
        if let FirmwareReleaseDate::Dated(at) = machine.firmware_date {
            board_entries.push(LabeledValue::new(
                "Firmware date",
                ValueCell::Time {
                    at,
                    format: LocalizedTimeFormat::Date,
                },
            ));
        }
        Some(Section::new("Board", dictionary_table(board_entries)))
    }
}

impl From<&MatchingModuleBank> for Section {
    fn from(bank: &MatchingModuleBank) -> Self {
        let module = &bank.module;
        let speed = match module.transfer_rate {
            MemoryTransferRate::Reported {
                megatransfers_per_second,
            } => Some(LabeledValue::new(
                "Speed",
                Quantity::measured(
                    f64::from(megatransfers_per_second),
                    DisplayUnit::MegatransfersPerSecond,
                    0,
                ),
            )),
            MemoryTransferRate::Unreported => None,
        };
        let identity = [
            ("Manufacturer", &module.manufacturer),
            ("Part number", &module.part_number),
            ("Type", &module.kind),
        ]
        .into_iter()
        .filter_map(|(key, value)| match value {
            HardwareText::Reported(text) => Some(LabeledValue::new(key, text.as_str())),
            HardwareText::Unreported => None,
        });
        let module_count = (bank.slot_locators.len() > 1)
            .then(|| LabeledValue::new("Modules", Quantity::count(bank.slot_locators.len())));
        Section::new(
            "Module",
            dictionary_table(
                identity
                    .chain(speed)
                    .chain(module_count)
                    .chain([LabeledValue::new(
                        "Module size",
                        Quantity::size(module.size),
                    )]),
            ),
        )
    }
}

fn slots_section(bank: &MatchingModuleBank) -> Section {
    Section::new(
        "Slots",
        dictionary_table(bank.slot_locators.iter().map(|slot_locator| {
            LabeledValue::new(slot_locator.clone(), Quantity::size(bank.module.size))
        })),
    )
}

impl MemorySlotIndicator {
    pub fn hover_card(&self) -> Vec<Section> {
        [
            Section::from(&self.matching_module_bank),
            slots_section(&self.matching_module_bank),
        ]
        .into_iter()
        .chain(self.board_section())
        .collect::<Vec<_>>()
    }
}

pub struct MemorySlot<'model> {
    pub memory_board: &'model MemoryBoardGroup,
    pub slot: MemorySlotIndicator,
}

impl<'model> PanelNode<'model> for MemorySlot<'model> {
    type Message = MemoryBoardMessage;
    type Interaction = MemoryBoardInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::Named(self.slot.matching_module_bank.bank_title().into())
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::Memory(Weight::Regular).into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        self.memory_board
            .hardware
            .hover_card_with(self.slot.hover_card())
    }
}

impl<'model> Indicator<'model> for MemorySlot<'model> {
    type Reading = HostHardware;

    fn reading(&self) -> Held<'model, HostHardware> {
        Held::from(&self.memory_board.hardware)
    }

    fn readout(
        &self,
        _hardware: &'model HostHardware,
        config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        IndicatorReadout {
            label: ReadoutLabel::Labeled(
                Quantity::size(self.slot.matching_module_bank.total_size())
                    .localized_text(config.calendar.locale),
            ),
            ..IndicatorReadout::default()
        }
    }
}

impl MemoryBoardGroup {
    pub(super) fn memory_slots(&self) -> Vec<MemorySlot<'_>> {
        let Some(hardware) = self.hardware.get() else {
            return Vec::new();
        };
        matching_module_banks(&hardware.memory)
            .into_iter()
            .enumerate()
            .map(|(bank_index, matching_module_bank)| MemorySlot {
                memory_board: self,
                slot: MemorySlotIndicator {
                    matching_module_bank,
                    machine: if bank_index == 0 {
                        hardware.machine.clone()
                    } else {
                        MachineInfo::default()
                    },
                },
            })
            .collect()
    }
}
