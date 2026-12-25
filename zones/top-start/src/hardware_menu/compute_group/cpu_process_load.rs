use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{Element, Subscription, widget::Space};
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardedNode, DrawPlacement, GroupState, IndicatorState, Liveness, NodeAction, NodeStateMessage,
    NodeValue, PanelItem, PanelNode,
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{
            Caption, SectionBody, SectionContent, headed_table, shown_hover_card::HoverCard,
        },
        keyed_record_table::{ColumnHeading, TableRecord},
        latest_source_value::LatestSourceValue,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::{DisplayUnit, Quantity},
    shell_theme::{
        menu_row_metrics::menu_metrics, status_look::StatusLook, themed_text::panel_figures,
    },
};
use sottomano_system_readings::{
    Source,
    cpu_memory_compute::cpu_busy_processes::{CpuBusyProcesses, CpuBusyProcessesSource},
};
use sottomano_toml_config::Config;
use uom::si::ratio::ratio;

use super::cpu_load::busy_level;

const CPU_PROCESS_LOAD_GLYPH: Phosphor = Phosphor::ListBullets(Weight::Regular);

pub struct CpuProcessLoad {
    pub busy_processes: LatestSourceValue<CpuBusyProcessesSource>,
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum CpuProcessLoadMessage {
    BusyProcesses(Result<CpuBusyProcesses, <CpuBusyProcessesSource as Source>::SourceError>),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for CpuProcessLoadMessage {
    fn from(message: NodeStateMessage) -> Self {
        CpuProcessLoadMessage::State(message)
    }
}

impl CpuProcessLoad {
    fn icon_view<'node>(&self, config: &Config) -> Element<'node, CpuProcessLoadMessage> {
        let look = match self
            .busy_processes
            .get()
            .and_then(|busy_processes| busy_processes.processes.first())
        {
            Some(busiest) => StatusLook {
                severity: busy_level(
                    busiest.busy_threads,
                    config.panel_menus.hardware.compute.cpu_load,
                ),
                ..StatusLook::default()
            },
            None => StatusLook::default(),
        };
        IconGlyph::from(CPU_PROCESS_LOAD_GLYPH)
            .view(config.theme.font.icon_size_px, look.glyph_color())
    }

    fn value_view<'node>(
        &'node self,
        config: &'node Config,
    ) -> Element<'node, CpuProcessLoadMessage> {
        NodeValue::from(&self.busy_processes).view(config, |busy_processes| {
            match busy_processes.processes.first() {
                Some(busiest) => panel_figures(
                    &config.theme.font,
                    format!(
                        "{} {:.1}",
                        busiest.name,
                        busiest.busy_threads.get::<ratio>()
                    ),
                )
                .into(),
                None => Space::new().into(),
            }
        })
    }
}

impl PanelNode for CpuProcessLoad {
    type Message = CpuProcessLoadMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        (): Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, CpuProcessLoadMessage> {
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| self.icon_view(config))
                    .value(self.value_view(config))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(self.icon_view(config))
                .value(self.value_view(config))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => self.value_view(config),
        }
    }

    fn update(
        &mut self,
        message: CpuProcessLoadMessage,
        _config: &Config,
        clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<CpuProcessLoadMessage> {
        match message {
            CpuProcessLoadMessage::BusyProcesses(delivery) => {
                self.busy_processes.receive(delivery, clock);
                NodeAction::None
            }
            CpuProcessLoadMessage::State(message) => self.state.update(message, parent_state),
        }
    }

    fn subscription(
        &self,
        _config: &Config,
        parent_state: Self::ParentState<'_>,
    ) -> Subscription<CpuProcessLoadMessage> {
        match self.state.liveness(parent_state) {
            Liveness::Closed => Subscription::none(),
            Liveness::Shown | Liveness::Open => source_subscription(CpuBusyProcessesSource)
                .map(CpuProcessLoadMessage::BusyProcesses),
        }
    }
}

impl CardedNode for CpuProcessLoad {
    fn name(&self) -> NodeName {
        NodeName::fixed(CpuBusyProcessesSource::NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        (): Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let busy_processes = self.busy_processes.section(|busy_processes| {
            if busy_processes.processes.is_empty() {
                return SectionBody {
                    caption: Caption::Uncaptioned,
                    content: SectionContent::Paragraph("no busy processes".into()),
                };
            }
            SectionBody {
                caption: Caption::Captioned(
                    "Threads is how many CPU threads each process kept busy over the last half \
                     second; share divides that by all logical CPUs."
                        .into(),
                ),
                content: SectionContent::Table(
                    headed_table(
                        [
                            ColumnHeading::titled("Threads"),
                            ColumnHeading::titled("Share"),
                        ],
                        busy_processes.processes.iter().map(|process| {
                            TableRecord::with_cells(
                                process.name.clone(),
                                [
                                    Quantity::measured(
                                        process.busy_threads.get::<ratio>(),
                                        DisplayUnit::Unitless,
                                        1,
                                    )
                                    .into(),
                                    Quantity::share(process.machine_share).into(),
                                ],
                            )
                            .level(busy_level(
                                process.busy_threads,
                                config.panel_menus.hardware.compute.cpu_load,
                            ))
                        }),
                    )
                    .truncated_to(config.hover_cards.maximum_table_rows),
                ),
            }
        });
        self.gestures(config, ()).hover_card(vec![busy_processes])
    }
}
