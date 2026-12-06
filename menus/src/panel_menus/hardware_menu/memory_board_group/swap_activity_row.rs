use std::num::NonZeroUsize;

use bytesize::ByteSize;
use chrono::Locale;
use iced::Element;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{
            Section, SectionTable, SectionTitle, dictionary_table,
            hover_card_source_delivery::HoverCard,
        },
        value_cells::LabeledValue,
    },
    localized_text::localized_quantities::Quantity,
    shell_theme::status_look::StatusLook,
};
use sottomano_system_readings::{
    SnapshotSource,
    cpu_memory_compute::swap_paging_activity::{Swap, SwapActivity, SwappedProcesses},
};
use sottomano_toml_config::severity::Severity;
use uom::si::{
    f64::{InformationRate, Ratio},
    information_rate::byte_per_second,
    ratio::ratio,
};

use super::{MemoryBoardGroup, MemoryBoardGroupNode, MemoryBoardInteraction, MemoryBoardSource};
use crate::group_indicators::{
    group_indicator::{GroupIndicator, IndicatorRefresh, PanelVisibility},
    indicator_drawing::{IndicatorReadout, ReadoutBadge, ReadoutGauge, ReadoutLabel},
    indicator_group_content::GroupEvent,
    panel_node::{
        BoxedNode, Liveness, NodeAlerts, NodeKey, NodePlacement, PanelNode, source_node::SourceNode,
    },
};

const SWAP_ACTIVITY_GLYPH: Phosphor = Phosphor::ArrowsClockwise(Weight::Regular);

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

pub fn swapped_processes_sections(swapped_processes: &SwappedProcesses) -> Vec<Section> {
    vec![Section::new(
        SectionTitle::captioned(
            "Swap use",
            "Private memory of each process that sits in swap; swapped shared memory is not \
             counted.",
        ),
        swapped_process_table(swapped_processes),
    )]
}

pub fn swap_activity_indicator(activity: &SwapActivity, locale: Locale) -> GroupIndicator<'_> {
    let state = StatusLook {
        severity: match swap_share(activity) {
            Some(share) if share.get::<ratio>() > SWAP_WARNING_SHARE => Severity::Warning,
            _ => Severity::Normal,
        },
        ..StatusLook::default()
    };
    GroupIndicator::glyph_only(
        SwapActivity::NAME,
        Phosphor::ArrowsClockwise(Weight::Regular).into(),
    )
    .with_status_look(state)
    .with_readout(IndicatorReadout {
        label: paging_label(activity, locale),
        gauge: match swap_share(activity) {
            Some(fill) => ReadoutGauge::Gauged { fill, live: fill },
            None => ReadoutGauge::Ungauged,
        },
        badge: ReadoutBadge::Unbadged,
    })
    .with_panel_visibility(match activity.swap {
        Swap::NotConfigured => PanelVisibility::Hidden,
        Swap::Configured { .. } => PanelVisibility::Shown,
    })
    .with_hover_card(Box::new(move |_| swap_activity_hover_card(activity)))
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

impl MemoryBoardGroup {
    pub(super) fn swap_activity_rows(&self, locale: Locale) -> Vec<GroupIndicator<'_>> {
        self.swap_activity
            .indicator_rows(
                |held_snapshot| swap_activity_indicator(held_snapshot, locale).when_shown(),
                SWAP_ACTIVITY_GLYPH.into(),
            )
            .into_iter()
            .map(|row| self.wired_swap_activity_indicator(row))
            .collect()
    }

    fn wired_swap_activity_indicator<'view>(
        &'view self,
        swap_indicator: GroupIndicator<'view>,
    ) -> GroupIndicator<'view> {
        swap_indicator
            .with_hover_card(Box::new(move |_| {
                let mut sections = self
                    .swap_activity
                    .sections_described_by(swap_activity_hover_card);
                sections.extend(
                    self.swapped_processes
                        .sections_described_by(swapped_processes_sections),
                );
                sections
            }))
            .refreshed_by(MemoryBoardInteraction::Refresh(MemoryBoardSource::Swap))
    }
}

pub struct SwapActivityRow<'model> {
    pub group: MemoryBoardGroupNode<'model>,
    pub indicator: GroupIndicator<'model>,
}

impl<'model> PanelNode<'model> for SwapActivityRow<'model> {
    fn key(&self) -> NodeKey {
        NodeKey::Row(self.indicator.indicator_key(&self.group.identity()))
    }

    fn liveness(&self) -> Liveness {
        self.indicator
            .node_liveness(&self.group.identity(), self.group.node_states)
    }

    fn alerts(&self, clock: Clock) -> NodeAlerts {
        self.indicator
            .node_alerts(&self.group.identity(), self.group.config, clock)
    }

    fn children(&self, _clock: Clock) -> Vec<BoxedNode<'model>> {
        let group = self.group;
        vec![Box::new(SourceNode {
            key: NodeKey::Source {
                owner: Box::new(self.key()),
                source: SwappedProcesses::NAME,
            },
            liveness: Liveness::Closed,
            subscribe: move || super::swapped_processes_card_sources(group.config),
        }) as BoxedNode<'model>]
    }

    fn hover_card(&self, clock: Clock) -> Option<HoverCard> {
        self.indicator.node_hover_card(
            &self.group.identity(),
            &self.group.title(),
            self.group.node_states,
            &self.children(clock),
            clock,
        )
    }

    fn refresh(&self, _clock: Clock) -> IndicatorRefresh {
        self.indicator.refresh.clone()
    }

    fn view(
        self: Box<Self>,
        placement: NodePlacement,
        clock: Clock,
    ) -> Element<'model, GroupEvent> {
        let Self { group, indicator } = *self;
        indicator.node_view(
            &group.identity(),
            group.config,
            group.node_states,
            placement,
            clock,
        )
    }
}
