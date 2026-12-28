use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::popovers::ControlledValue;
use iced::{Element, widget::Space};
use sottomano_panel_nodes::group_indicators::{
    gauge::Gauge,
    node_tree::{ChildState, IndicatorNode, NodeValue, SectionNode, panel_node::PanelNode},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Caption, Section, SectionBody, hover_card_figure_payloads::ThreadCell},
        value_cells::LabeledValue,
    },
    localized_text::localized_quantities::Quantity,
    shell_theme::status_look::StatusLook,
};
use sottomano_system_readings::{
    Source,
    cpu_memory_compute::cpu_core_loads::{CpuCoreLoads, CpuCoreLoadsSource, LoadSplit},
};
use sottomano_toml_config::{
    Config,
    percentage::Percentage,
    severity::{Severity, SeverityLimits},
};
use uom::si::f64::Ratio;

use super::{
    ComputeGroup, ComputeIndicatorMessage, ComputeInput,
    chiplet_live_state::ChipletLiveState,
    core_grid_sections::{CoreGridSection, PerCoreSample},
    cpu_load::busy_level,
};

const CPU_CHIPLET_LOAD_GLYPH: Phosphor = Phosphor::SquaresFour(Weight::Regular);

enum CoreDeepIdle {
    Measured(Ratio),
    Unmeasured,
}

struct CoreLoadSample {
    core: u32,
    busy: Ratio,
    split: LoadSplit,
    deep_idle: CoreDeepIdle,
    level: Severity,
}

fn mean_share(shares: impl Iterator<Item = Ratio>) -> Option<Ratio> {
    let collected: Vec<Ratio> = shares.collect();
    let count = collected.len();
    (count > 0).then(|| collected.into_iter().sum::<Ratio>() / count as f64)
}

impl ChipletLiveState<'_> {
    pub fn core_load_section(
        &self,
        loads: &CpuCoreLoads,
        cpu_load: SeverityLimits<Percentage>,
    ) -> SectionBody {
        let samples: Vec<CoreLoadSample> = loads
            .cores
            .iter()
            .map(|load| CoreLoadSample {
                core: load.core,
                busy: load.busy,
                split: load.split,
                deep_idle: match loads.deep_idle.iter().find(|idle| idle.core == load.core) {
                    Some(idle) => CoreDeepIdle::Measured(idle.share),
                    None => CoreDeepIdle::Unmeasured,
                },
                level: busy_level(load.busy, cpu_load),
            })
            .collect();
        let grid = CoreGridSection {
            topology: &loads.topology,
            samples: &samples,
        };
        SectionBody {
            caption: Caption::Captioned(
                "Each square is one physical core in core-number order, not die position, split \
                 into its hardware threads; bar height shows how busy each thread was over the \
                 last sample."
                    .into(),
            ),
            ..grid.body(
                |group| self.title(group),
                |group, members| {
                    let mean = |share: fn(&CoreLoadSample) -> Ratio| {
                        mean_share(members.iter().map(|sample| share(sample)))
                    };
                    let load = mean(|sample| sample.busy).map(|busy| {
                        LabeledValue::new("Load", Quantity::share(busy))
                            .level(busy_level(busy, cpu_load))
                    });
                    let user = mean(|sample| sample.split.user)
                        .map(|user| LabeledValue::new("User", Quantity::share(user)));
                    let kernel = mean(|sample| sample.split.system)
                        .map(|system| LabeledValue::new("Kernel", Quantity::share(system)));
                    let deep_idle =
                        mean_share(members.iter().filter_map(|sample| match sample.deep_idle {
                            CoreDeepIdle::Measured(share) => Some(share),
                            CoreDeepIdle::Unmeasured => None,
                        }))
                        .map(|idle| LabeledValue::new("Deep sleep", Quantity::share(idle)));
                    load.into_iter()
                        .chain(user)
                        .chain(kernel)
                        .chain(deep_idle)
                        .chain(self.cache_traffic_facts(group))
                        .collect()
                },
            )
        }
    }
}

impl PerCoreSample for CoreLoadSample {
    fn core_index(&self) -> u32 {
        self.core
    }

    fn thread_cell(&self) -> ThreadCell {
        ThreadCell {
            fill: self.busy,
            level: self.level,
        }
    }
}

pub struct CpuChipletLoad {
    pub state: ChildState,
    pub sections: BTreeMap<CpuChipletLoadSection, SectionNode<CpuChipletLoad>>,
}

fn busiest_chiplet_load(loads: &CpuCoreLoads) -> Option<Ratio> {
    loads
        .topology
        .core_groups
        .iter()
        .filter_map(|group| {
            mean_share(
                loads
                    .cores
                    .iter()
                    .filter(|load| group.contains(load.core))
                    .map(|load| load.busy),
            )
        })
        .max_by(|first, second| first.value.total_cmp(&second.value))
}

fn chiplet_look(busiest_load: Ratio, config: &Config) -> StatusLook {
    StatusLook {
        severity: busy_level(busiest_load, config.panel_menus.hardware.compute.cpu_load),
        ..StatusLook::default()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CpuChipletLoadSection {
    CoreLoads,
}

impl Default for CpuChipletLoad {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::from([(
                CpuChipletLoadSection::CoreLoads,
                SectionNode::<CpuChipletLoad>::listed(CpuCoreLoadsSource::NAME, core_loads_section),
            )]),
        }
    }
}

impl Display for CpuChipletLoad {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(CpuCoreLoadsSource::NAME)
    }
}

fn core_loads_section(
    _node: &CpuChipletLoad,
    input: ComputeInput<'_>,
    config: &Config,
    _clock: Clock,
) -> Section {
    input.readings.core_loads.section(|loads| {
        input
            .readings
            .live()
            .core_load_section(loads, config.panel_menus.hardware.compute.cpu_load)
    })
}

impl Index<CpuChipletLoadSection> for CpuChipletLoad {
    type Output = SectionNode<CpuChipletLoad>;

    fn index(&self, section: CpuChipletLoadSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for CpuChipletLoad {
    type ChildKey = CpuChipletLoadSection;
    type Child = SectionNode<CpuChipletLoad>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = ComputeInput<'parent>;
    type Message = ComputeIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = CpuChipletLoadSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<ComputeGroup> for CpuChipletLoad {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn icon<'node>(
        &'node self,
        input: ComputeInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, ComputeIndicatorMessage> {
        let look = match input
            .readings
            .core_loads
            .get()
            .and_then(busiest_chiplet_load)
        {
            Some(busiest_load) => chiplet_look(busiest_load, config),
            None => StatusLook::default(),
        };
        IconGlyph::from(CPU_CHIPLET_LOAD_GLYPH)
            .view(config.theme.font.icon_size_px, look.glyph_color())
    }

    fn value<'node>(
        &'node self,
        input: ComputeInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, ComputeIndicatorMessage> {
        ControlledValue::Uncontrolled(NodeValue::from(&input.readings.core_loads).view(
            config,
            |loads| {
                match busiest_chiplet_load(loads) {
                    Some(busiest_load) => Gauge::new(
                        busiest_load,
                        chiplet_look(busiest_load, config),
                        config.theme.font.icon_size_px,
                        config.theme.line_widths.fill_gauges,
                    )
                    .into(),
                    None => Space::new().into(),
                }
            },
        ))
    }
}
