use std::num::NonZeroUsize;

use bytesize::ByteSize;
use chrono::Locale;
use iced::Element;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table, hover_card_source_delivery::HoverCard},
        value_cells::LabeledValue,
    },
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
use sottomano_toml_config::severity::{Crossing, Severity, SeverityLimits};

use super::{MemoryBoardGroup, MemoryBoardGroupNode, MemoryBoardInteraction, MemoryBoardSource};
use crate::group_indicators::{
    gauge::percent_fill,
    group_indicator::{GroupIndicator, IndicatorRefresh},
    indicator_alert::IndicatorAlert,
    indicator_drawing::{IndicatorReadout, ReadoutBadge, ReadoutGauge, ReadoutLabel},
    indicator_group_content::GroupEvent,
    panel_node::{
        BoxedNode, Liveness, NodeAlerts, NodeKey, NodePlacement, PanelNode, source_node::SourceNode,
    },
};

pub(super) const MEMORY_USAGE_GLYPH: Phosphor = Phosphor::Memory(Weight::Regular);

const LISTED_PROCESSES: NonZeroUsize = NonZeroUsize::new(10).unwrap();
const FULL_PERCENT_LIMITS: SeverityLimits<i64> = SeverityLimits {
    warning: 75,
    critical: 90,
};

pub fn memory_processes_sections(memory_processes: &MemoryProcesses) -> Vec<Section> {
    vec![Section::new(
        "Resident memory",
        dictionary_table(memory_processes.processes.iter().map(|process| {
            LabeledValue::new(process.name.clone(), Quantity::size(process.resident))
        }))
        .truncated_to(LISTED_PROCESSES),
    )]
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
    .also_from_menu_handle()
    .with_state_toast(
        SeverityToast::new(Severity::Critical, "RAM almost full")
            .with_body(toast_body)
            .with_progress(NotificationProgress::Measured(fill)),
    )
}

pub fn memory_indicator(memory: &Memory, locale: Locale) -> GroupIndicator<'_> {
    let fill = percent_fill(memory.percent());
    GroupIndicator::glyph_only(Memory::NAME, Phosphor::Memory(Weight::Regular).into())
        .with_alert(memory_alert(memory, locale))
        .with_readout(IndicatorReadout {
            label: ReadoutLabel::Unlabeled,
            gauge: ReadoutGauge::Gauged { fill, live: fill },
            badge: ReadoutBadge::Unbadged,
        })
        .with_hover_card(Box::new(move |_| memory_hover_card(memory)))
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

impl MemoryBoardGroup {
    pub(super) fn memory_usage_rows(&self, locale: Locale) -> Vec<GroupIndicator<'_>> {
        self.memory
            .indicator_rows(
                |held_snapshot| vec![memory_indicator(held_snapshot, locale)],
                MEMORY_USAGE_GLYPH.into(),
            )
            .into_iter()
            .map(|row| self.memory_usage_indicator(row))
            .collect()
    }

    pub(super) fn memory_usage_indicator<'view>(
        &'view self,
        usage_indicator: GroupIndicator<'view>,
    ) -> GroupIndicator<'view> {
        usage_indicator
            .with_hover_card(Box::new(move |_| {
                let mut sections = self.memory.sections_described_by(memory_hover_card);
                sections.extend(
                    self.memory_processes
                        .sections_described_by(memory_processes_sections),
                );
                sections
            }))
            .refreshed_by(MemoryBoardInteraction::Refresh(MemoryBoardSource::Memory))
    }
}

pub struct MemoryUsageRow<'model> {
    pub group: MemoryBoardGroupNode<'model>,
    pub indicator: GroupIndicator<'model>,
}

impl<'model> PanelNode<'model> for MemoryUsageRow<'model> {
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
                source: MemoryProcesses::NAME,
            },
            liveness: Liveness::Closed,
            subscribe: move || super::memory_processes_card_sources(group.config),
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
