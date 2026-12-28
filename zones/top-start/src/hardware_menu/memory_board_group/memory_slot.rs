use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use bytesize::ByteSize;
use corredo::{popovers::ControlledValue, theming::text_color};
use iced::Element;
use sottomano_panel_nodes::group_indicators::node_tree::{
    ChildState, IndicatorNode, NodeValue, Presence, SectionNode, panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{SectionBody, dictionary_table},
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_key::NodeName,
    localized_text::{
        localized_quantities::{DisplayUnit, Quantity},
        localized_time::LocalizedTimeFormat,
    },
    shell_theme::themed_text::panel_figures,
};
use sottomano_system_readings::{
    Source,
    host_machine_identity::{
        fwupd_firmware_upgrades::FirmwareReleaseDate,
        hostname1_os_identity::MachineInfo,
        udev_hardware_identity::{
            HardwareText, HostHardwareSource, MemoryModule, MemorySlotModule, MemoryTransferRate,
        },
    },
};
use sottomano_toml_config::Config;

use super::{MemoryBoardGroup, MemoryIndicatorMessage, MemoryInput};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatchingModuleBank {
    pub slot_locators: Vec<String>,
    pub module: MemoryModule,
}

impl MatchingModuleBank {
    pub fn bank_title(&self) -> String {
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

fn board_entries(machine: &MachineInfo) -> Vec<LabeledValue> {
    if machine.hardware_vendor == HardwareText::Unreported
        && machine.hardware_model == HardwareText::Unreported
    {
        return Vec::new();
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
    board_entries
}

impl From<&MatchingModuleBank> for SectionBody {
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
        SectionBody::from(dictionary_table(
            identity
                .chain(speed)
                .chain(module_count)
                .chain([LabeledValue::new(
                    "Module size",
                    Quantity::size(module.size),
                )]),
        ))
    }
}

fn slots_section(bank: &MatchingModuleBank) -> SectionBody {
    SectionBody::from(dictionary_table(bank.slot_locators.iter().map(
        |slot_locator| LabeledValue::new(slot_locator.clone(), Quantity::size(bank.module.size)),
    )))
}

pub enum SlotBoard {
    Described(MachineInfo),
    Undescribed,
}

impl SlotBoard {
    fn entries(&self) -> Vec<LabeledValue> {
        match self {
            SlotBoard::Described(machine) => board_entries(machine),
            SlotBoard::Undescribed => Vec::new(),
        }
    }
}

pub struct MemorySlot {
    pub state: ChildState,
    pub name: NodeName,
    pub bank: MatchingModuleBank,
    pub board: SlotBoard,
    pub sections: BTreeMap<MemorySlotSection, SectionNode<MemorySlot>>,
}

impl MemorySlot {
    pub(crate) fn listed_sections() -> BTreeMap<MemorySlotSection, SectionNode<MemorySlot>> {
        BTreeMap::from([
            (
                MemorySlotSection::Module,
                SectionNode::<MemorySlot>::listed(
                    HostHardwareSource::NAME,
                    |node, input, _config, _clock| {
                        input.hardware.section(|_| SectionBody::from(&node.bank))
                    },
                ),
            ),
            (
                MemorySlotSection::Slots,
                SectionNode::<MemorySlot>::listed("Slots", |node, input, _config, _clock| {
                    input.hardware.section(|_| slots_section(&node.bank))
                }),
            ),
            (
                MemorySlotSection::Board,
                SectionNode::<MemorySlot> {
                    title: "Board",
                    presence: |node, _input| {
                        if node.board.entries().is_empty() {
                            Presence::Unlisted
                        } else {
                            Presence::Listed
                        }
                    },
                    draw: |node, input, _config, _clock| {
                        input
                            .hardware
                            .section(|_| SectionBody::from(dictionary_table(node.board.entries())))
                    },
                },
            ),
        ])
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MemorySlotSection {
    Module,
    Slots,
    Board,
}

impl MemorySlot {
    #[must_use]
    pub fn new(name: NodeName, bank: MatchingModuleBank, board: SlotBoard) -> Self {
        Self {
            state: ChildState::default(),
            name,
            bank,
            board,
            sections: Self::listed_sections(),
        }
    }
}

impl Display for MemorySlot {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        self.name.fmt(formatter)
    }
}

impl Index<MemorySlotSection> for MemorySlot {
    type Output = SectionNode<MemorySlot>;

    fn index(&self, section: MemorySlotSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for MemorySlot {
    type ChildKey = MemorySlotSection;
    type Child = SectionNode<MemorySlot>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = MemoryInput<'parent>;
    type Message = MemoryIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = MemorySlotSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<MemoryBoardGroup> for MemorySlot {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn icon<'node>(
        &'node self,
        _input: MemoryInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, MemoryIndicatorMessage> {
        IconGlyph::from(Phosphor::Memory(Weight::Regular))
            .view(config.theme.font.icon_size_px, text_color)
    }

    fn value<'node>(
        &'node self,
        input: MemoryInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, MemoryIndicatorMessage> {
        ControlledValue::Uncontrolled(NodeValue::from(input.hardware).view(config, |_hardware| {
            panel_figures(
                &config.theme.font,
                Quantity::size(self.bank.total_size()).localized_text(config.calendar.locale),
            )
            .into()
        }))
    }
}
