use std::num::NonZeroUsize;

use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{Element, Subscription};
use sottomano_panel_nodes::group_indicators::{
    gauge::Gauge,
    indicator_alert::NodeAlert,
    node_tree::{
        CardedNode, DrawPlacement, GroupState, IndicatorState, Liveness, NodeAction,
        NodeStateMessage, NodeValue, PanelItem, PanelNode,
    },
    subscribed_snapshot::SubscribedSnapshot,
};
use sottomano_surfaces::{
    background_runtime::{background_work::snapshot_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{
            Caption, Section, SectionBody, SectionContent, dictionary_table,
            hover_card_figure_payloads::ThreadCell, hover_card_source_delivery::HoverCard,
        },
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
    shell_theme::{menu_row_metrics::menu_metrics, status_look::StatusLook},
};
use sottomano_system_readings::{
    SnapshotFetch, SnapshotSource,
    cpu_memory_compute::{
        cpu_busy_processes::CpuBusyProcesses,
        cpu_core_loads::{CpuCoreLoads, CpuUsage, LoadSplit},
    },
};
use sottomano_toml_config::{Config, severity::Severity};
use uom::si::{f64::Ratio, ratio::percent};

use super::{
    ComputeReadings,
    chiplet_live_state::ChipletLiveState,
    core_grid_sections::{CoreGridSection, PerCoreSample},
};

pub(super) const CPU_LOAD_GLYPH: Phosphor = Phosphor::Cpu(Weight::Regular);

const LISTED_PROCESSES: NonZeroUsize = NonZeroUsize::new(10).unwrap();

fn busy_level(busy: Ratio) -> Severity {
    if busy > Ratio::new::<percent>(90.0) {
        Severity::Critical
    } else if busy > Ratio::new::<percent>(70.0) {
        Severity::Warning
    } else {
        Severity::Normal
    }
}

enum CoreDeepIdle {
    Measured(Ratio),
    Unmeasured,
}

struct CoreLoadSample {
    core: u32,
    busy: Ratio,
    split: LoadSplit,
    deep_idle: CoreDeepIdle,
}

fn mean_share(shares: impl Iterator<Item = Ratio>) -> Option<Ratio> {
    let collected: Vec<Ratio> = shares.collect();
    let count = collected.len();
    (count > 0).then(|| collected.into_iter().sum::<Ratio>() / count as f64)
}

impl ChipletLiveState<'_> {
    pub fn core_load_section(&self, loads: &CpuCoreLoads) -> SectionBody {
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
                        LabeledValue::new("Load", Quantity::share(busy)).level(busy_level(busy))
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
            level: busy_level(self.busy),
        }
    }
}

pub struct CpuLoad {
    pub usage: SubscribedSnapshot<CpuUsage>,
    pub busy_processes: SubscribedSnapshot<CpuBusyProcesses>,
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum CpuLoadMessage {
    Usage(SnapshotFetch<CpuUsage>),
    BusyProcesses(SnapshotFetch<CpuBusyProcesses>),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for CpuLoadMessage {
    fn from(message: NodeStateMessage) -> Self {
        CpuLoadMessage::State(message)
    }
}

impl CpuLoad {
    fn icon_view<'node>(&self, config: &Config) -> Element<'node, CpuLoadMessage> {
        let look = match self.usage.get() {
            Some(usage) => StatusLook {
                severity: busy_level(usage.busy),
                ..StatusLook::default()
            },
            None => StatusLook::default(),
        };

        IconGlyph::from(CPU_LOAD_GLYPH).view(config.theme.font.icon_size_px, look.glyph_color())
    }

    fn value_view<'node>(&'node self, config: &'node Config) -> Element<'node, CpuLoadMessage> {
        NodeValue::from(&self.usage).view(config, |usage| {
            Gauge::new(
                usage.busy,
                StatusLook {
                    severity: busy_level(usage.busy),
                    ..StatusLook::default()
                },
                config.theme.font.icon_size_px,
                config.theme.line_widths.fill_gauges,
            )
            .into()
        })
    }
}

impl PanelNode for CpuLoad {
    type Message = CpuLoadMessage;
    type FromParent<'parent> = &'parent ComputeReadings;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, CpuLoadMessage> {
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
        message: CpuLoadMessage,
        config: &Config,
        clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<CpuLoadMessage> {
        match message {
            CpuLoadMessage::Usage(delivery) => {
                self.usage.receive(delivery, clock);
                let Some(usage) = self.usage.get() else {
                    return NodeAction::None;
                };
                self.state.raised(
                    NodeAlert::from(busy_level(usage.busy)),
                    &self.name(),
                    config,
                    clock,
                    parent_state,
                )
            }
            CpuLoadMessage::BusyProcesses(delivery) => {
                self.busy_processes.receive(delivery, clock);
                NodeAction::None
            }
            CpuLoadMessage::State(message) => self.state.update(message, parent_state),
        }
    }

    fn subscription(
        &self,
        _config: &Config,
        parent_state: Self::ParentState<'_>,
    ) -> Subscription<CpuLoadMessage> {
        match self.state.liveness(parent_state) {
            Liveness::Closed => Subscription::none(),
            Liveness::Shown => snapshot_subscription::<CpuUsage>(()).map(CpuLoadMessage::Usage),
            Liveness::Open => Subscription::batch([
                snapshot_subscription::<CpuUsage>(()).map(CpuLoadMessage::Usage),
                snapshot_subscription::<CpuBusyProcesses>(()).map(CpuLoadMessage::BusyProcesses),
            ]),
        }
    }
}

impl CardedNode for CpuLoad {
    fn name(&self) -> NodeName {
        NodeName::fixed(CpuUsage::NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let readings = from_parent;
        let sections: Vec<Section> = {
            let live = readings.live();
            let usage_sections = self.usage.section(|usage| {
                SectionBody::from(dictionary_table([LabeledValue::new(
                    "CPU load",
                    Quantity::share(usage.busy),
                )]))
            });
            let busy_processes = self.busy_processes.section(|busy_processes| {
                if busy_processes.processes.is_empty() {
                    return SectionBody {
                        caption: Caption::Uncaptioned,
                        content: SectionContent::Paragraph("no busy processes".into()),
                    };
                }
                SectionBody {
                    caption: Caption::Captioned(
                        "Share of all CPU threads each process kept busy over the last half \
                         second."
                            .into(),
                    ),
                    content: SectionContent::Table(
                        dictionary_table(busy_processes.processes.iter().map(|process| {
                            LabeledValue::new(process.name.clone(), Quantity::share(process.busy))
                                .level(busy_level(process.busy))
                        }))
                        .truncated_to(LISTED_PROCESSES),
                    ),
                }
            });
            vec![
                usage_sections,
                busy_processes,
                readings
                    .core_loads
                    .section(|loads| live.core_load_section(loads)),
            ]
        };
        self.gestures(config, from_parent).hover_card(sections)
    }
}
