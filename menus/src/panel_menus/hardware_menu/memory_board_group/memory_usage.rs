use std::num::NonZeroUsize;

use bytesize::ByteSize;
use chrono::Locale;
use iced::Subscription;
use sottomano_surfaces::{
    background_runtime::{
        background_work::{first_delivery, snapshot_subscription},
        clock::Clock,
    },
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table, hover_card_source_delivery::AlertWatch},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
    notification_toasts::{
        ongoing_toast::{NotificationProgress, SeverityToast},
        toast_body::definition_list,
    },
};
use sottomano_system_readings::{
    SnapshotSource,
    cpu_memory_compute::memory_usage::{Memory, MemoryProcesses},
};
use sottomano_toml_config::{
    Config,
    severity::{Crossing, Severity, SeverityLimits},
};

use super::{MemoryBoardGroup, MemoryBoardInteraction, MemoryBoardMessage};
use crate::group_indicators::{
    gauge::percent_fill,
    indicator_alert::IndicatorAlert,
    indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutGauge},
    panel_node::{CardSection, ErasedNode, ErasedSection, Held, Indicator, PanelNode, Refresh},
};

const LISTED_PROCESSES: NonZeroUsize = NonZeroUsize::new(10).unwrap();
const FULL_PERCENT_LIMITS: SeverityLimits<i64> = SeverityLimits {
    warning: 75,
    critical: 90,
};

pub fn memory_processes_section(memory_processes: &MemoryProcesses) -> Section {
    Section::new(
        "Resident memory",
        dictionary_table(memory_processes.processes.iter().map(|process| {
            LabeledValue::new(process.name.clone(), Quantity::size(process.resident))
        }))
        .truncated_to(LISTED_PROCESSES),
    )
}

pub fn memory_alert(memory: &Memory, locale: Locale) -> IndicatorAlert {
    let fill = percent_fill(memory.percent());
    let available_bytes = memory
        .total
        .as_u64()
        .checked_sub(memory.used.as_u64())
        .expect("used memory is derived as MemTotal minus MemAvailable");
    let toast_body = definition_list([
        ("Used", Quantity::size(memory.used).localized_text(locale)),
        (
            "Available",
            Quantity::size(ByteSize::b(available_bytes)).localized_text(locale),
        ),
    ]);
    IndicatorAlert::crossing(
        Memory::NAME,
        Crossing::Above,
        &memory.percent(),
        &FULL_PERCENT_LIMITS,
        |percent| format!("{percent} %"),
    )
    .with_state_toast(
        SeverityToast::new(Severity::Critical, "RAM almost full")
            .with_body(toast_body)
            .with_progress(NotificationProgress::Measured(fill)),
    )
}

pub fn memory_hover_card(memory: &Memory) -> Vec<Section> {
    vec![Section::new(
        "Usage",
        dictionary_table([
            LabeledValue::new("RAM used", Quantity::share(percent_fill(memory.percent()))),
            LabeledValue::new("Used", Quantity::size(memory.used)),
            LabeledValue::new("Total", Quantity::size(memory.total)),
        ]),
    )]
}

pub struct MemoryUsage<'model> {
    pub memory_board: &'model MemoryBoardGroup,
}

impl<'model> PanelNode<'model> for MemoryUsage<'model> {
    type Message = MemoryBoardMessage;
    type Interaction = MemoryBoardInteraction;
    type Child = ErasedNode<'model>;

    fn name(&self) -> NodeName {
        NodeName::fixed(Memory::NAME)
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::Memory(Weight::Regular).into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<ErasedNode<'model>> {
        let memory_board = self.memory_board;
        memory_board
            .memory
            .sections_described_by(memory_hover_card)
            .into_iter()
            .map(ErasedNode::from)
            .chain([ErasedSection(MemoryProcessesSection { memory_board }).into()])
            .collect()
    }
}

impl<'model> Indicator<'model> for MemoryUsage<'model> {
    type Reading = Memory;

    fn default_watch(&self) -> AlertWatch {
        AlertWatch::Watched
    }

    fn reading(&self) -> Held<'model, Memory> {
        Held::from(&self.memory_board.memory)
    }

    fn readout(
        &self,
        memory: &'model Memory,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        let fill = percent_fill(memory.percent());
        IndicatorReadout {
            gauge: ReadoutGauge::Gauged { fill, live: fill },
            ..IndicatorReadout::default()
        }
    }

    fn alert(
        &self,
        memory: &'model Memory,
        config: &'model Config,
        _clock: Clock,
    ) -> IndicatorAlert {
        memory_alert(memory, config.calendar.locale)
    }

    fn refresh(&self, _config: &Config) -> Refresh<MemoryBoardMessage, MemoryBoardInteraction> {
        Refresh::Fetch(first_delivery::<Memory>(()).map(MemoryBoardMessage::Memory))
    }
}

pub struct MemoryProcessesSection<'model> {
    pub memory_board: &'model MemoryBoardGroup,
}

impl<'model> PanelNode<'model> for MemoryProcessesSection<'model> {
    type Message = MemoryBoardMessage;
    type Interaction = MemoryBoardInteraction;
    type Child = ErasedNode<'model>;

    fn name(&self) -> NodeName {
        NodeName::fixed(MemoryProcesses::NAME)
    }

    fn source(&self, _config: &Config) -> Subscription<MemoryBoardMessage> {
        snapshot_subscription::<MemoryProcesses>(()).map(MemoryBoardMessage::MemoryProcessesFetched)
    }
}

impl<'model> CardSection<'model> for MemoryProcessesSection<'model> {
    fn section(&self, _clock: Clock) -> Section {
        self.memory_board
            .memory_processes
            .section_described_by(memory_processes_section)
    }
}
