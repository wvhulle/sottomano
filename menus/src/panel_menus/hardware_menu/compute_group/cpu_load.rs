use std::num::NonZeroUsize;

use iced::Subscription;
use sottomano_surfaces::{
    background_runtime::{
        background_work::{first_delivery, snapshot_subscription},
        clock::Clock,
    },
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{
            Section, SectionTitle, dictionary_table, hover_card_figure_payloads::ThreadCell,
        },
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
};
use sottomano_system_readings::{
    SnapshotSource,
    cpu_memory_compute::{
        amd_l3_pmu_cache_traffic::L3CacheTraffic,
        cpu_busy_processes::CpuBusyProcesses,
        cpu_core_loads::{CpuCoreLoads, CpuUsage, LoadSplit},
    },
};
use sottomano_toml_config::{Config, severity::Severity};
use uom::si::{f64::Ratio, ratio::percent};

use super::{
    ComputeGroup, ComputeInteraction, ComputeMessage,
    chiplet_live_state::ChipletLiveState,
    core_grid_sections::{CoreGridSection, PerCoreSample},
};
use crate::{
    group_indicators::{
        indicator_alert::IndicatorAlert,
        indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutGauge},
        panel_node::{
            CardSection, ErasedNode, ErasedSection, Held, Indicator, PanelNode, Refresh,
            SharedSource,
        },
    },
    panel_menus::menu_routing::PanelMenusMessage,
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
    pub fn core_load_section(&self, loads: &CpuCoreLoads) -> Section {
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
        grid.section(
            SectionTitle::captioned(
                "Cores",
                "Each square is one physical core in core-number order, not die position, split \
                 into its hardware threads; bar height shows how busy each thread was over the \
                 last sample.",
            ),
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

pub(super) fn cpu_usage_hover_card(usage: &CpuUsage) -> Vec<Section> {
    vec![Section::new(
        "Usage",
        dictionary_table([LabeledValue::new("CPU load", Quantity::share(usage.busy))]),
    )]
}

pub fn cpu_busy_processes_section(cpu_busy_processes: &CpuBusyProcesses) -> Section {
    Section::new(
        SectionTitle::captioned(
            "Processes",
            "Share of all CPU threads each process kept busy over the last half second.",
        ),
        dictionary_table(cpu_busy_processes.processes.iter().map(|process| {
            LabeledValue::new(process.name.clone(), Quantity::share(process.busy))
                .level(busy_level(process.busy))
        }))
        .truncated_to(LISTED_PROCESSES),
    )
}

pub struct CpuLoad<'model> {
    pub compute: &'model ComputeGroup,
}

impl<'model> PanelNode<'model> for CpuLoad<'model> {
    type Message = ComputeMessage;
    type Interaction = ComputeInteraction;
    type Child = ErasedNode<'model>;

    fn name(&self) -> NodeName {
        NodeName::fixed(CpuUsage::NAME)
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(CPU_LOAD_GLYPH.into())
    }

    fn source(&self, _config: &Config) -> Subscription<ComputeMessage> {
        snapshot_subscription::<CpuUsage>(()).map(ComputeMessage::CpuLoad)
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<ErasedNode<'model>> {
        let compute = self.compute;
        compute
            .cpu_load
            .sections_described_by(cpu_usage_hover_card)
            .into_iter()
            .map(ErasedNode::from)
            .chain([
                ErasedSection(CpuBusyProcessesSection { compute }).into(),
                ErasedSection(CoreLoadsSection { compute }).into(),
                SharedSource::listed(L3CacheTraffic::NAME, || {
                    snapshot_subscription::<L3CacheTraffic>(())
                        .map(ComputeMessage::CacheTrafficFetched)
                        .map(PanelMenusMessage::from)
                }),
            ])
            .collect()
    }
}

impl<'model> Indicator<'model> for CpuLoad<'model> {
    type Reading = CpuUsage;

    fn reading(&self) -> Held<'model, CpuUsage> {
        Held::from(&self.compute.cpu_load)
    }

    fn readout(
        &self,
        usage: &'model CpuUsage,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        IndicatorReadout {
            gauge: ReadoutGauge::Gauged {
                fill: usage.busy,
                live: usage.busy,
            },
            ..IndicatorReadout::default()
        }
    }

    fn alert(
        &self,
        usage: &'model CpuUsage,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorAlert {
        IndicatorAlert::of_severity(CpuUsage::NAME, busy_level(usage.busy))
    }

    fn refresh(&self, _config: &Config) -> Refresh<ComputeMessage, ComputeInteraction> {
        Refresh::Fetch(first_delivery::<CpuUsage>(()).map(ComputeMessage::CpuLoad))
    }
}

pub struct CpuBusyProcessesSection<'model> {
    pub compute: &'model ComputeGroup,
}

impl<'model> PanelNode<'model> for CpuBusyProcessesSection<'model> {
    type Message = ComputeMessage;
    type Interaction = ComputeInteraction;
    type Child = ErasedNode<'model>;

    fn name(&self) -> NodeName {
        NodeName::fixed(CpuBusyProcesses::NAME)
    }

    fn source(&self, _config: &Config) -> Subscription<ComputeMessage> {
        snapshot_subscription::<CpuBusyProcesses>(()).map(ComputeMessage::CpuBusyProcessesFetched)
    }
}

impl<'model> CardSection<'model> for CpuBusyProcessesSection<'model> {
    fn section(&self, _clock: Clock) -> Section {
        self.compute
            .cpu_busy_processes
            .section_described_by(cpu_busy_processes_section)
    }
}

pub struct CoreLoadsSection<'model> {
    pub compute: &'model ComputeGroup,
}

impl<'model> PanelNode<'model> for CoreLoadsSection<'model> {
    type Message = ComputeMessage;
    type Interaction = ComputeInteraction;
    type Child = ErasedNode<'model>;

    fn name(&self) -> NodeName {
        NodeName::fixed(CpuCoreLoads::NAME)
    }

    fn source(&self, _config: &Config) -> Subscription<ComputeMessage> {
        snapshot_subscription::<CpuCoreLoads>(()).map(ComputeMessage::CoreLoadsFetched)
    }
}

impl<'model> CardSection<'model> for CoreLoadsSection<'model> {
    fn section(&self, _clock: Clock) -> Section {
        let live = self.compute.live();
        self.compute
            .core_loads
            .section_described_by(|loads| live.core_load_section(loads))
    }
}
