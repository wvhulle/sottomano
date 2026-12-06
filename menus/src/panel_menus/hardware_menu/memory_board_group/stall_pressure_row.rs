use chrono::Locale;
use iced::Element;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, headed_table, hover_card_source_delivery::HoverCard},
        keyed_record_table::{ColumnHeading, TableRecord},
    },
    localized_text::localized_quantities::Quantity,
    shell_theme::status_look::StatusLook,
};
use sottomano_system_readings::{
    SnapshotSource,
    cpu_memory_compute::memory_stall_pressure::{MemoryStallPressure, StallAverages},
};
use sottomano_toml_config::severity::Severity;
use uom::si::ratio::percent;

use super::{MemoryBoardGroup, MemoryBoardGroupNode, MemoryBoardInteraction, MemoryBoardSource};
use crate::group_indicators::{
    group_indicator::{GroupIndicator, IndicatorRefresh},
    indicator_drawing::{IndicatorReadout, ReadoutBadge, ReadoutGauge, ReadoutLabel},
    indicator_group_content::GroupEvent,
    panel_node::{Liveness, NodeAlerts, NodeKey, NodePlacement, PanelNode},
};

const STALL_PRESSURE_GLYPH: Phosphor = Phosphor::Gauge(Weight::Regular);

const STALL_WARNING_PERCENT: f64 = 20.0;
const STALL_CRITICAL_PERCENT: f64 = 40.0;

const STALL_WINDOW_HEADINGS: [ColumnHeading; 3] = [
    ColumnHeading::titled("10 s"),
    ColumnHeading::titled("1 min"),
    ColumnHeading::titled("5 min"),
];

struct StalledTasksRow {
    stalled_tasks: &'static str,
    averages: StallAverages,
}

impl From<StalledTasksRow> for TableRecord<3> {
    fn from(stalled_tasks_row: StalledTasksRow) -> Self {
        TableRecord::with_cells(
            stalled_tasks_row.stalled_tasks,
            [
                Quantity::share(stalled_tasks_row.averages.last_10_seconds).into(),
                Quantity::share(stalled_tasks_row.averages.last_minute).into(),
                Quantity::share(stalled_tasks_row.averages.last_5_minutes).into(),
            ],
        )
    }
}

pub fn memory_stall_indicator(
    pressure: &MemoryStallPressure,
    locale: Locale,
) -> GroupIndicator<'_> {
    let state = StatusLook {
        severity: match pressure.some.last_minute.get::<percent>() {
            stalled if stalled >= STALL_CRITICAL_PERCENT => Severity::Critical,
            stalled if stalled >= STALL_WARNING_PERCENT => Severity::Warning,
            _ => Severity::Normal,
        },
        ..StatusLook::default()
    };
    GroupIndicator::glyph_only(
        MemoryStallPressure::NAME,
        Phosphor::Gauge(Weight::Regular).into(),
    )
    .with_status_look(state)
    .with_readout(IndicatorReadout {
        label: ReadoutLabel::Labeled(
            Quantity::share(pressure.some.last_minute).localized_text(locale),
        ),
        gauge: ReadoutGauge::Ungauged,
        badge: ReadoutBadge::Unbadged,
    })
    .with_hover_card(Box::new(move |_| memory_stall_hover_card(pressure)))
}

pub fn memory_stall_hover_card(pressure: &MemoryStallPressure) -> Vec<Section> {
    vec![Section::new(
        "Averages",
        headed_table(
            STALL_WINDOW_HEADINGS,
            [
                StalledTasksRow {
                    stalled_tasks: "Some tasks stalled",
                    averages: pressure.some,
                },
                StalledTasksRow {
                    stalled_tasks: "All tasks stalled",
                    averages: pressure.full,
                },
            ],
        ),
    )]
}

impl MemoryBoardGroup {
    pub(super) fn stall_pressure_rows(&self, locale: Locale) -> Vec<GroupIndicator<'_>> {
        self.stall_pressure
            .indicator_rows(
                |held_snapshot| memory_stall_indicator(held_snapshot, locale).when_shown(),
                STALL_PRESSURE_GLYPH.into(),
            )
            .into_iter()
            .map(|row| self.wired_stall_pressure_indicator(row))
            .collect()
    }

    fn wired_stall_pressure_indicator<'view>(
        &'view self,
        pressure_indicator: GroupIndicator<'view>,
    ) -> GroupIndicator<'view> {
        pressure_indicator
            .with_hover_card(Box::new(move |_| {
                self.stall_pressure
                    .sections_described_by(memory_stall_hover_card)
            }))
            .refreshed_by(MemoryBoardInteraction::Refresh(MemoryBoardSource::Pressure))
    }
}

pub struct StallPressureRow<'model> {
    pub group: MemoryBoardGroupNode<'model>,
    pub indicator: GroupIndicator<'model>,
}

impl<'model> PanelNode<'model> for StallPressureRow<'model> {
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
