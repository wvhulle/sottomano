use bytesize::ByteSize;
use corredo::{
    popovers::{MenuRow, MenuRowContent},
    theming::text_color,
};
use iced::Element;
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage, NodeValue,
    PanelItem, PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{
            Section, SectionBadge, SectionBody, dictionary_table,
            hover_card_source_delivery::HoverCard,
        },
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::NodeName,
    localized_text::{
        localized_quantities::{DisplayUnit, Quantity},
        localized_time::LocalizedTimeFormat,
    },
    shell_theme::{menu_row_metrics::menu_metrics, themed_text::panel_figures},
};
use sottomano_system_readings::host_machine_identity::{
    fwupd_firmware_upgrades::FirmwareReleaseDate,
    hostname1_os_identity::MachineInfo,
    udev_hardware_identity::{HardwareText, MemoryModule, MemorySlotModule, MemoryTransferRate},
};
use sottomano_toml_config::Config;

use super::MemoryBoardReadings;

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

fn board_section(machine: &MachineInfo) -> Option<Section> {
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
    if board_entries.is_empty() {
        return None;
    }
    Some(Section {
        title: "Board",
        badge: SectionBadge::ShellBuilt,
        body: SectionBody::from(dictionary_table(board_entries)),
    })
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

pub struct MemorySlot {
    pub name: NodeName,
    pub bank: MatchingModuleBank,
    pub board: SlotBoard,
    pub state: IndicatorState,
}

impl MemorySlot {
    pub fn sections(&self, readings: &MemoryBoardReadings) -> Vec<Section> {
        let board = match &self.board {
            SlotBoard::Described(machine) => board_section(machine),
            SlotBoard::Undescribed => None,
        };
        [
            readings.hardware.section(|_| SectionBody::from(&self.bank)),
            Section {
                title: "Slots",
                badge: SectionBadge::ShellBuilt,
                body: slots_section(&self.bank),
            },
        ]
        .into_iter()
        .chain(board)
        .collect()
    }

    fn value_view<'node>(
        &'node self,
        config: &'node Config,
        readings: &'node MemoryBoardReadings,
    ) -> Element<'node, NodeStateMessage> {
        NodeValue::from(&readings.hardware).view(config, |_hardware| {
            panel_figures(
                &config.theme.font,
                Quantity::size(self.bank.total_size()).localized_text(config.calendar.locale),
            )
            .into()
        })
    }
}

impl PanelNode for MemorySlot {
    type Message = NodeStateMessage;
    type FromParent<'parent> = &'parent MemoryBoardReadings;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, NodeStateMessage> {
        fn icon_view<'node>(config: &Config) -> Element<'node, NodeStateMessage> {
            IconGlyph::from(Phosphor::Memory(Weight::Regular))
                .view(config.theme.font.icon_size_px, text_color)
        }

        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name.to_string())
                    .icon(move |_engagement| icon_view(config))
                    .value(self.value_view(config, from_parent))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(icon_view(config))
                .value(self.value_view(config, from_parent))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => self.value_view(config, from_parent),
        }
    }

    fn update(
        &mut self,
        message: NodeStateMessage,
        _config: &Config,
        _clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<NodeStateMessage> {
        self.state.update(message, parent_state)
    }
}

impl CardedNode for MemorySlot {
    fn name(&self) -> NodeName {
        self.name.clone()
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        self.gestures(config, from_parent)
            .hover_card(self.sections(from_parent))
    }
}
