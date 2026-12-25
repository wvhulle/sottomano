use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{Element, widget::Space};
use sottomano_panel_nodes::group_indicators::{
    gauge::Gauge,
    node_tree::{
        CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage,
        NodeValue, PanelItem, PanelNode,
    },
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{
            Caption, SectionBody, hover_card_figure_payloads::ThreadCell,
            shown_hover_card::HoverCard,
        },
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
    shell_theme::{menu_row_metrics::menu_metrics, status_look::StatusLook},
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
    chiplet_live_state::{ChipletLiveState, CoreLoadsFromParent},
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
    pub state: IndicatorState,
}

impl CpuChipletLoad {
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
}

impl PanelNode for CpuChipletLoad {
    type Message = NodeStateMessage;
    type FromParent<'parent> = CoreLoadsFromParent<'parent>;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, NodeStateMessage> {
        let busiest_load = from_parent
            .core_loads
            .get()
            .and_then(Self::busiest_chiplet_load);
        let look = match busiest_load {
            Some(busy) => StatusLook {
                severity: busy_level(busy, config.panel_menus.hardware.compute.cpu_load),
                ..StatusLook::default()
            },
            None => StatusLook::default(),
        };
        let icon_view = move || {
            IconGlyph::from(CPU_CHIPLET_LOAD_GLYPH)
                .view(config.theme.font.icon_size_px, look.glyph_color())
        };
        let value_view = || {
            NodeValue::from(from_parent.core_loads).view(config, |loads| {
                match Self::busiest_chiplet_load(loads) {
                    Some(busy) => Gauge::new(
                        busy,
                        StatusLook {
                            severity: busy_level(
                                busy,
                                config.panel_menus.hardware.compute.cpu_load,
                            ),
                            ..StatusLook::default()
                        },
                        config.theme.font.icon_size_px,
                        config.theme.line_widths.fill_gauges,
                    )
                    .into(),
                    None => Space::new().into(),
                }
            })
        };
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view())
                    .value(value_view())
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(icon_view()).value(value_view()).view(
                &self.state,
                parent_state,
                config,
            ),
            DrawPlacement::Handle(_) => value_view(),
        }
    }

    fn update(
        &mut self,
        message: NodeStateMessage,
        _config: &Config,
        _clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<NodeStateMessage> {
        self.state.update(message, parent_state)
    }
}

impl CardedNode for CpuChipletLoad {
    fn name(&self) -> NodeName {
        NodeName::fixed(CpuCoreLoadsSource::NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let live = from_parent.live;
        let per_chiplet = from_parent.core_loads.section(|loads| {
            live.core_load_section(loads, config.panel_menus.hardware.compute.cpu_load)
        });
        self.gestures(config, from_parent)
            .hover_card(vec![per_chiplet])
    }
}
