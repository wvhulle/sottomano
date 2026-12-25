use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{Element, Subscription};
use sottomano_panel_nodes::group_indicators::{
    indicator_alert::NodeAlert,
    node_tree::{
        CardedNode, DrawPlacement, GroupState, IndicatorState, Liveness, NodeAction,
        NodeStateMessage, NodeValue, PanelItem, PanelNode,
    },
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{SectionBody, headed_table, shown_hover_card::HoverCard},
        keyed_record_table::{ColumnHeading, TableRecord},
        latest_source_value::LatestSourceValue,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
    shell_theme::{
        menu_row_metrics::menu_metrics, status_look::StatusLook, themed_text::panel_figures,
    },
};
use sottomano_system_readings::{
    Source,
    cpu_memory_compute::memory_stall_pressure::{
        MemoryStallPressure, MemoryStallPressureSource, StallAverages,
    },
};
use sottomano_toml_config::{Config, severity::Severity};
use uom::si::ratio::percent;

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
    pub pressure: LatestSourceValue<MemoryStallPressureSource>,
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum StallPressureMessage {
    Pressure(Result<MemoryStallPressure, <MemoryStallPressureSource as Source>::SourceError>),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for StallPressureMessage {
    fn from(message: NodeStateMessage) -> Self {
        StallPressureMessage::State(message)
    }
}

impl StallPressure {
    fn icon_view<'node>(
        &self,
        config: &Config,
        clock: Clock,
    ) -> Element<'node, StallPressureMessage> {
        let look = match self.pressure.get() {
            Some(pressure) => StatusLook {
                severity: stall_level(pressure),
                ..StatusLook::default()
            },
            None => StatusLook::default(),
        };
        let look = self.state.recovery.shown_look(look, clock);

        IconGlyph::from(Phosphor::Gauge(Weight::Regular))
            .view(config.theme.font.icon_size_px, look.glyph_color())
    }

    fn value_view<'node>(
        &'node self,
        config: &'node Config,
    ) -> Element<'node, StallPressureMessage> {
        NodeValue::from(&self.pressure).view(config, |pressure| {
            panel_figures(
                &config.theme.font,
                Quantity::share(pressure.some.last_minute).localized_text(config.calendar.locale),
            )
            .into()
        })
    }
}

impl PanelNode for StallPressure {
    type Message = StallPressureMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, StallPressureMessage> {
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| self.icon_view(config, clock))
                    .value(self.value_view(config))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(self.icon_view(config, clock))
                .value(self.value_view(config))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => self.value_view(config),
        }
    }

    fn update(
        &mut self,
        message: StallPressureMessage,
        config: &Config,
        clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<StallPressureMessage> {
        match message {
            StallPressureMessage::Pressure(delivery) => {
                self.pressure.receive(delivery, clock);
                let Some(pressure) = self.pressure.get() else {
                    return NodeAction::None;
                };
                self.state.raised(
                    &NodeAlert::from(stall_level(pressure)),
                    &self.name(),
                    config,
                    clock,
                    parent_state,
                )
            }
            StallPressureMessage::State(message) => self.state.update(message, parent_state),
        }
    }

    fn subscription(
        &self,
        _config: &Config,
        parent_state: Self::ParentState<'_>,
    ) -> Subscription<StallPressureMessage> {
        match self.state.liveness(parent_state) {
            Liveness::Closed => Subscription::none(),
            Liveness::Open | Liveness::Shown => {
                source_subscription(MemoryStallPressureSource).map(StallPressureMessage::Pressure)
            }
        }
    }
}

impl CardedNode for StallPressure {
    fn name(&self) -> NodeName {
        NodeName::fixed(MemoryStallPressureSource::NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let sections = { self.pressure.section(memory_stall_section) };
        self.gestures(config, from_parent).hover_card([sections])
    }
}
