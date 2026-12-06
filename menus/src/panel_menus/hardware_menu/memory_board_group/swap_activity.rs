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
        hover_card_body::{Section, SectionTable, SectionTitle, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
};
use sottomano_system_readings::{
    SnapshotSource,
    cpu_memory_compute::swap_paging_activity::{Swap, SwapActivity, SwappedProcesses},
};
use sottomano_toml_config::{Config, severity::Severity};
use uom::si::{
    f64::{InformationRate, Ratio},
    information_rate::byte_per_second,
    ratio::ratio,
};

use super::{MemoryBoardGroup, MemoryBoardInteraction, MemoryBoardMessage};
use crate::group_indicators::{
    indicator_alert::IndicatorAlert,
    indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutGauge, ReadoutLabel},
    panel_node::{
        CardSection, ErasedNode, ErasedSection, Held, Indicator, PanelNode, Presence, Refresh,
    },
};

const SWAP_WARNING_SHARE: f64 = 0.9;
const NOTICEABLE_PAGING: ByteSize = ByteSize::mib(1);
const LISTED_PROCESSES: NonZeroUsize = NonZeroUsize::new(10).unwrap();

fn paging_rate(bytes_per_second: ByteSize) -> Quantity {
    Quantity::transfer_rate(InformationRate::new::<byte_per_second>(
        bytes_per_second.as_u64() as f64,
    ))
}

fn swap_share(activity: &SwapActivity) -> Option<Ratio> {
    match activity.swap {
        Swap::Configured { used, total } if total.as_u64() > 0 => Some(Ratio::new::<ratio>(
            used.as_u64() as f64 / total.as_u64() as f64,
        )),
        Swap::Configured { .. } | Swap::NotConfigured => None,
    }
}

fn swapped_process_table(swapped: &SwappedProcesses) -> SectionTable {
    dictionary_table(
        swapped.processes.iter().map(|process| {
            LabeledValue::new(process.name.clone(), Quantity::size(process.swapped))
        }),
    )
    .truncated_to(LISTED_PROCESSES)
}

pub fn swapped_processes_section(swapped_processes: &SwappedProcesses) -> Section {
    Section::new(
        SectionTitle::captioned(
            "Swap use",
            "Private memory of each process that sits in swap; swapped shared memory is not \
             counted.",
        ),
        swapped_process_table(swapped_processes),
    )
}

fn paging_label(activity: &SwapActivity, locale: Locale) -> ReadoutLabel {
    let (direction, busiest) = if activity.paged_in_per_second >= activity.paged_out_per_second {
        ("in", activity.paged_in_per_second)
    } else {
        ("out", activity.paged_out_per_second)
    };
    if busiest >= NOTICEABLE_PAGING {
        ReadoutLabel::Labeled(format!(
            "{direction} {}",
            paging_rate(busiest).localized_text(locale)
        ))
    } else {
        ReadoutLabel::Unlabeled
    }
}

pub fn swap_activity_hover_card(activity: &SwapActivity) -> Vec<Section> {
    let occupancy_rows = match activity.swap {
        Swap::NotConfigured => vec![LabeledValue::new("Swap", "none")],
        Swap::Configured { used, total } => vec![
            LabeledValue::new("Used", Quantity::size(used)),
            LabeledValue::new("Total", Quantity::size(total)),
        ],
    };
    vec![Section::new(
        "Usage",
        dictionary_table(occupancy_rows.into_iter().chain([
            LabeledValue::new("Swapped in", paging_rate(activity.paged_in_per_second)),
            LabeledValue::new("Swapped out", paging_rate(activity.paged_out_per_second)),
        ])),
    )]
}

pub struct SwapPaging<'model> {
    pub memory_board: &'model MemoryBoardGroup,
}

impl<'model> PanelNode<'model> for SwapPaging<'model> {
    type Message = MemoryBoardMessage;
    type Interaction = MemoryBoardInteraction;
    type Child = ErasedNode<'model>;

    fn name(&self) -> NodeName {
        NodeName::fixed(SwapActivity::NAME)
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::ArrowsClockwise(Weight::Regular).into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<ErasedNode<'model>> {
        let memory_board = self.memory_board;
        memory_board
            .swap_activity
            .sections_described_by(swap_activity_hover_card)
            .into_iter()
            .map(ErasedNode::from)
            .chain([ErasedSection(SwappedProcessesSection { memory_board }).into()])
            .collect()
    }
}

impl<'model> Indicator<'model> for SwapPaging<'model> {
    type Reading = SwapActivity;

    fn reading(&self) -> Held<'model, SwapActivity> {
        Held::from(&self.memory_board.swap_activity)
    }

    fn listed(&self, activity: &'model SwapActivity) -> Presence {
        match activity.swap {
            Swap::NotConfigured => Presence::Unlisted,
            Swap::Configured { .. } => Presence::Listed,
        }
    }

    fn readout(
        &self,
        activity: &'model SwapActivity,
        config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        IndicatorReadout {
            label: paging_label(activity, config.calendar.locale),
            gauge: match swap_share(activity) {
                Some(fill) => ReadoutGauge::Gauged { fill, live: fill },
                None => ReadoutGauge::Ungauged,
            },
            ..IndicatorReadout::default()
        }
    }

    fn alert(
        &self,
        activity: &'model SwapActivity,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorAlert {
        IndicatorAlert::of_severity(
            SwapActivity::NAME,
            match swap_share(activity) {
                Some(share) if share.get::<ratio>() > SWAP_WARNING_SHARE => Severity::Warning,
                _ => Severity::Normal,
            },
        )
    }

    fn refresh(&self, _config: &Config) -> Refresh<MemoryBoardMessage, MemoryBoardInteraction> {
        Refresh::Fetch(first_delivery::<SwapActivity>(()).map(MemoryBoardMessage::SwapActivity))
    }
}

pub struct SwappedProcessesSection<'model> {
    pub memory_board: &'model MemoryBoardGroup,
}

impl<'model> PanelNode<'model> for SwappedProcessesSection<'model> {
    type Message = MemoryBoardMessage;
    type Interaction = MemoryBoardInteraction;
    type Child = ErasedNode<'model>;

    fn name(&self) -> NodeName {
        NodeName::fixed(SwappedProcesses::NAME)
    }

    fn source(&self, _config: &Config) -> Subscription<MemoryBoardMessage> {
        snapshot_subscription::<SwappedProcesses>(())
            .map(MemoryBoardMessage::SwappedProcessesFetched)
    }
}

impl<'model> CardSection<'model> for SwappedProcessesSection<'model> {
    fn section(&self, _clock: Clock) -> Section {
        self.memory_board
            .swapped_processes
            .section_described_by(swapped_processes_section)
    }
}
