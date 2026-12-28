use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::popovers::ControlledValue;
use iced::{Element, Subscription, widget::Space};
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
        hover_card_body::{Caption, Section, SectionBody, SectionContent, headed_table},
        keyed_record_table::{ColumnHeading, TableRecord},
        latest_source_value::LatestSourceValue,
    },
    localized_text::localized_quantities::{DisplayUnit, Quantity},
    shell_theme::{status_look::StatusLook, themed_text::panel_figures},
};
use sottomano_system_readings::{
    Source, cpu_memory_compute::cpu_busy_processes::CpuBusyProcessesSource,
};
use sottomano_toml_config::Config;
use uom::si::ratio::ratio;

use super::{ComputeGroup, ComputeIndicatorMessage, ComputeInput, cpu_load::busy_level};

const CPU_PROCESS_LOAD_GLYPH: Phosphor = Phosphor::ListBullets(Weight::Regular);

pub struct CpuProcessLoad {
    pub state: ChildState,
    pub busy_processes: LatestSourceValue<CpuBusyProcessesSource>,
    pub sections: BTreeMap<CpuProcessLoadSection, SectionNode<CpuProcessLoad>>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CpuProcessLoadSection {
    BusyProcesses,
}

impl Default for CpuProcessLoad {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            busy_processes: LatestSourceValue::default(),
            sections: BTreeMap::from([(
                CpuProcessLoadSection::BusyProcesses,
                SectionNode::<CpuProcessLoad>::listed(
                    CpuBusyProcessesSource::NAME,
                    CpuProcessLoad::busy_processes_section,
                ),
            )]),
        }
    }
}

impl Display for CpuProcessLoad {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(CpuBusyProcessesSource::NAME)
    }
}

impl CpuProcessLoad {
    fn busy_processes_section(
        &self,
        _input: ComputeInput<'_>,
        config: &Config,
        _clock: Clock,
    ) -> Section {
        self.busy_processes.section(|busy_processes| {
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
        })
    }
}

impl Index<CpuProcessLoadSection> for CpuProcessLoad {
    type Output = SectionNode<CpuProcessLoad>;

    fn index(&self, section: CpuProcessLoadSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for CpuProcessLoad {
    type ChildKey = CpuProcessLoadSection;
    type Child = SectionNode<CpuProcessLoad>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = ComputeInput<'parent>;
    type Message = ComputeIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = CpuProcessLoadSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<ComputeGroup> for CpuProcessLoad {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn icon<'node>(
        &'node self,
        _input: ComputeInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, ComputeIndicatorMessage> {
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

    fn value<'node>(
        &'node self,
        _input: ComputeInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, ComputeIndicatorMessage> {
        ControlledValue::Uncontrolled(NodeValue::from(&self.busy_processes).view(
            config,
            |busy_processes| {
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
            },
        ))
    }

    fn update(
        &mut self,
        message: ComputeIndicatorMessage,
        _input: ComputeInput<'_>,
        _config: &Config,
        clock: Clock,
    ) -> NodeAction<ChildEvent<ComputeIndicatorMessage>> {
        if let ComputeIndicatorMessage::BusyProcesses(delivery) = message {
            self.busy_processes.receive(delivery, clock);
        }
        NodeAction::None
    }

    fn subscription(
        &self,
        _input: ComputeInput<'_>,
        liveness: Liveness,
        _config: &Config,
    ) -> Subscription<ComputeIndicatorMessage> {
        match liveness {
            Liveness::Closed => Subscription::none(),
            Liveness::Open | Liveness::Shown => source_subscription(CpuBusyProcessesSource)
                .map(ComputeIndicatorMessage::BusyProcesses),
        }
    }
}
