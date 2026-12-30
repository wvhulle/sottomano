use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::popovers::ControlledValue;
use iced::{Element, Subscription};
use sottomano_panel_nodes::group_indicators::node_tree::{
    ChildEvent, ChildState, IndicatorNode, Liveness, NodeAction, NodeValue, SectionNode,
    panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{SectionBody, headed_table},
        keyed_record_table::{ColumnHeading, TableRecord},
        latest_source_value::LatestSourceValue,
    },
    localized_text::localized_quantities::Quantity,
    shell_theme::{status_look::StatusLook, themed_text::panel_figures},
};
use sottomano_system_readings::{
    Source,
    cpu_memory_compute::memory_stall_pressure::{
        MemoryStallPressure, MemoryStallPressureSource, StallAverages,
    },
};
use sottomano_toml_config::{Config, severity::Severity};
use uom::si::ratio::percent;

use super::{MemoryBoardGroup, MemoryIndicatorMessage, MemoryInput};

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

fn memory_stall_section(pressure: &MemoryStallPressure) -> SectionBody {
    SectionBody::from(headed_table(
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
    ))
}

fn stall_level(pressure: &MemoryStallPressure) -> Severity {
    match pressure.some.last_minute.get::<percent>() {
        stalled if stalled >= STALL_CRITICAL_PERCENT => Severity::Critical,
        stalled if stalled >= STALL_WARNING_PERCENT => Severity::Warning,
        _ => Severity::Normal,
    }
}

pub struct StallPressure {
    pub state: ChildState,
    pub pressure: LatestSourceValue<MemoryStallPressureSource>,
    pub sections: BTreeMap<StallPressureSection, SectionNode<StallPressure>>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StallPressureSection {
    StalledTasks,
}

impl Default for StallPressure {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            pressure: LatestSourceValue::default(),
            sections: BTreeMap::from([(
                StallPressureSection::StalledTasks,
                SectionNode::<StallPressure>::listed(
                    MemoryStallPressureSource::NAME,
                    |node, _input, _config, _clock| node.pressure.section(memory_stall_section),
                ),
            )]),
        }
    }
}

impl Display for StallPressure {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(MemoryStallPressureSource::NAME)
    }
}

impl Index<StallPressureSection> for StallPressure {
    type Output = SectionNode<StallPressure>;

    fn index(&self, section: StallPressureSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for StallPressure {
    type ChildKey = StallPressureSection;
    type Child = SectionNode<StallPressure>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = MemoryInput<'parent>;
    type Message = MemoryIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = StallPressureSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<MemoryBoardGroup> for StallPressure {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::Gauge(Weight::Regular).into()
    }

    fn icon<'node>(
        &'node self,
        _input: MemoryInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> Element<'node, MemoryIndicatorMessage> {
        let look = match self.pressure.get() {
            Some(pressure) => StatusLook {
                severity: stall_level(pressure),
                ..StatusLook::default()
            },
            None => StatusLook::default(),
        };
        let look = self.state.indicator().recovery.shown_look(look, clock);
        self.node_glyph()
            .view(config.theme.font.icon_size_px, look.glyph_color())
    }

    fn value<'node>(
        &'node self,
        _input: MemoryInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, MemoryIndicatorMessage> {
        ControlledValue::Uncontrolled(NodeValue::from(&self.pressure).view(config, |pressure| {
            panel_figures(
                &config.theme.font,
                Quantity::share(pressure.some.last_minute).localized_text(config.calendar.locale),
            )
            .into()
        }))
    }

    fn update(
        &mut self,
        message: MemoryIndicatorMessage,
        _input: MemoryInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ChildEvent<MemoryIndicatorMessage>> {
        let MemoryIndicatorMessage::StallPressure(delivery) = message else {
            return NodeAction::None;
        };
        self.pressure.receive(delivery, clock);
        match self.pressure.get() {
            Some(pressure) => {
                self.state
                    .indicator_mut()
                    .observed(stall_level(pressure), config, clock)
            }
            None => NodeAction::None,
        }
    }

    fn subscription(
        &self,
        _input: MemoryInput<'_>,
        liveness: Liveness,
        _config: &Config,
    ) -> Subscription<MemoryIndicatorMessage> {
        match liveness {
            Liveness::Closed => Subscription::none(),
            Liveness::Open | Liveness::Shown => source_subscription(MemoryStallPressureSource)
                .map(MemoryIndicatorMessage::StallPressure),
        }
    }
}
