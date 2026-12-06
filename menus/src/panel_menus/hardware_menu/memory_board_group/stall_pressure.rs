use sottomano_surfaces::{
    background_runtime::{background_work::first_delivery, clock::Clock},
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, headed_table},
        keyed_record_table::{ColumnHeading, TableRecord},
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
};
use sottomano_system_readings::{
    SnapshotSource,
    cpu_memory_compute::memory_stall_pressure::{MemoryStallPressure, StallAverages},
};
use sottomano_toml_config::{Config, severity::Severity};
use uom::si::ratio::percent;

use super::{MemoryBoardGroup, MemoryBoardInteraction, MemoryBoardMessage};
use crate::group_indicators::{
    indicator_alert::IndicatorAlert,
    indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutLabel},
    panel_node::{Held, Indicator, PanelNode, Refresh},
};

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

pub struct StallPressure<'model> {
    pub memory_board: &'model MemoryBoardGroup,
}

impl<'model> PanelNode<'model> for StallPressure<'model> {
    type Message = MemoryBoardMessage;
    type Interaction = MemoryBoardInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed(MemoryStallPressure::NAME)
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::Gauge(Weight::Regular).into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        self.memory_board
            .stall_pressure
            .sections_described_by(memory_stall_hover_card)
    }
}

impl<'model> Indicator<'model> for StallPressure<'model> {
    type Reading = MemoryStallPressure;

    fn reading(&self) -> Held<'model, MemoryStallPressure> {
        Held::from(&self.memory_board.stall_pressure)
    }

    fn readout(
        &self,
        pressure: &'model MemoryStallPressure,
        config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        IndicatorReadout {
            label: ReadoutLabel::Labeled(
                Quantity::share(pressure.some.last_minute).localized_text(config.calendar.locale),
            ),
            ..IndicatorReadout::default()
        }
    }

    fn alert(
        &self,
        pressure: &'model MemoryStallPressure,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorAlert {
        IndicatorAlert::of_severity(
            MemoryStallPressure::NAME,
            match pressure.some.last_minute.get::<percent>() {
                stalled if stalled >= STALL_CRITICAL_PERCENT => Severity::Critical,
                stalled if stalled >= STALL_WARNING_PERCENT => Severity::Warning,
                _ => Severity::Normal,
            },
        )
    }

    fn refresh(&self, _config: &Config) -> Refresh<MemoryBoardMessage, MemoryBoardInteraction> {
        Refresh::Fetch(
            first_delivery::<MemoryStallPressure>(()).map(MemoryBoardMessage::StallPressure),
        )
    }
}
