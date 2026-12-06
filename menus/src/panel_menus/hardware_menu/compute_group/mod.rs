use chrono::Locale;
use iced::Element;
use sottomano_surfaces::{
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::hover_card_body::hover_card_source_delivery::HoverCard,
    indicator_group_identity::IndicatorGroupTitle,
};
use sottomano_system_readings::SnapshotSource;

use self::{
    cpu_clock_limits_row::CpuClockLimitsRow, cpu_clock_row::CpuClockRow, cpu_load_row::CpuLoadRow,
    cpu_model_row::CpuModelRow, cpu_power_draw_row::CpuPowerDrawRow,
    cpu_temperature_row::CpuTemperatureRow, x3d_cache_preference_row::X3dCachePreferenceRow,
};
use crate::{
    group_indicators::{
        group_indicator::{GroupIndicator, IndicatorRefresh},
        indicator_group_content::{GroupEvent, IndicatorGroupHeader},
        panel_node::{
            BoxedNode, Liveness, NodeKey, NodeOpening, NodePlacement, PanelNode,
            source_node::SourceNode,
        },
    },
    group_menus::group_menu_state::GroupMenuState,
};

mod chiplet_clock_table;
mod chiplet_live_state;
mod core_grid_sections;
mod cpu_clock_limits_row;
mod cpu_clock_row;
mod cpu_load_row;
mod cpu_model_row;
mod cpu_power_draw_row;
mod cpu_temperature_row;
pub(crate) mod x3d_cache_preference_row;

use chiplet_live_state::ChipletLiveState;
use cpu_load_row::{CPU_LOAD_GLYPH, cpu_usage_indicator};
use iced::{Subscription, Task};
use sottomano_surfaces::{
    background_runtime::{
        background_work::{first_delivery, snapshot_subscription},
        clock::Clock,
    },
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity},
};
use sottomano_system_readings::{
    SnapshotDelivery,
    cpu_memory_compute::{
        amd_l3_pmu_cache_traffic::L3CacheTraffic,
        amd_x3d_cache_preference::X3dCachePreference,
        cpu_busy_processes::CpuBusyProcesses,
        cpu_clock_frequency::CpuClock,
        cpu_core_loads::{CpuCoreLoads, CpuUsage},
        cpu_power_draw::CpuPower,
        cpu_temperature::{CpuCoreTemperatures, Temperature},
    },
    host_machine_identity::udev_hardware_identity::HostHardware,
};
use sottomano_toml_config::{
    Config, panel_menus::hardware_menu::temperature_sensors::SensorConfig,
};

use crate::{
    group_indicators::{
        panel_node::NodeAlerts,
        subscribed_snapshot::SubscribedSnapshot,
        toggle_control::{ToggleControl, ToggleMessage},
    },
    panel_menus::menu_routing::PanelMenusMessage,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ComputeSource {
    CpuLoad,
    CpuClock,
    CpuTemperature,
    CpuPowerDraw,
    X3dCachePreference,
}

#[derive(Default)]
pub struct ComputeGroup {
    cpu_load: SubscribedSnapshot<CpuUsage>,
    cpu_clock: SubscribedSnapshot<CpuClock>,
    cpu_temperature: SubscribedSnapshot<Temperature>,
    cpu_power_draw: SubscribedSnapshot<CpuPower>,
    host_hardware: SubscribedSnapshot<HostHardware>,
    x3d_cache_preference: ToggleControl<X3dCachePreference>,
    core_loads: SubscribedSnapshot<CpuCoreLoads>,
    cpu_busy_processes: SubscribedSnapshot<CpuBusyProcesses>,
    core_temperatures: SubscribedSnapshot<CpuCoreTemperatures>,
    cache_traffic: SubscribedSnapshot<L3CacheTraffic>,
}

#[derive(Debug)]
pub enum ComputeMessage {
    HostHardware(Box<SnapshotDelivery<HostHardware>>),
    CpuLoad(SnapshotDelivery<CpuUsage>),
    CpuClock(SnapshotDelivery<CpuClock>),
    CpuTemperature(SnapshotDelivery<Temperature>),
    CpuPowerDraw(SnapshotDelivery<CpuPower>),
    X3dCachePreference(ToggleMessage<X3dCachePreference>),
    CoreLoadsFetched(SnapshotDelivery<CpuCoreLoads>),
    CpuBusyProcessesFetched(SnapshotDelivery<CpuBusyProcesses>),
    CoreTemperaturesFetched(SnapshotDelivery<CpuCoreTemperatures>),
    CacheTrafficFetched(SnapshotDelivery<L3CacheTraffic>),
}

#[derive(Debug, Clone, Copy)]
pub enum ComputeInteraction {
    X3dCachePreferencePressed,
    Refresh(ComputeSource),
}

fn cpu_load_card_sources(_: &Config) -> Subscription<PanelMenusMessage> {
    Subscription::batch([
        snapshot_subscription::<CpuCoreLoads>(()).map(ComputeMessage::CoreLoadsFetched),
        snapshot_subscription::<CpuBusyProcesses>(()).map(ComputeMessage::CpuBusyProcessesFetched),
        snapshot_subscription::<L3CacheTraffic>(()).map(ComputeMessage::CacheTrafficFetched),
    ])
    .map(PanelMenusMessage::from)
}

fn cpu_clock_card_sources(_: &Config) -> Subscription<PanelMenusMessage> {
    snapshot_subscription::<CpuCoreLoads>(())
        .map(ComputeMessage::CoreLoadsFetched)
        .map(PanelMenusMessage::from)
}

fn core_temperatures_card_sources(config: &Config) -> Subscription<PanelMenusMessage> {
    snapshot_subscription::<CpuCoreTemperatures>(
        config
            .panel_menus
            .hardware
            .compute
            .temperature_sensors
            .overrides(),
    )
    .map(ComputeMessage::CoreTemperaturesFetched)
    .map(PanelMenusMessage::from)
}

impl ComputeGroup {
    fn live(&self) -> ChipletLiveState<'_> {
        ChipletLiveState {
            clock: &self.cpu_clock,
            temperature: &self.cpu_temperature,
            cache_traffic: &self.cache_traffic,
        }
    }

    pub fn subscription(&self, sensor: &SensorConfig) -> Subscription<ComputeMessage> {
        Subscription::batch([
            snapshot_subscription::<Temperature>(sensor.clone())
                .map(ComputeMessage::CpuTemperature),
            ToggleControl::<X3dCachePreference>::subscription(())
                .map(ComputeMessage::X3dCachePreference),
        ])
    }

    pub fn update(&mut self, msg: ComputeMessage, clock: Clock) -> Task<ComputeMessage> {
        match msg {
            ComputeMessage::HostHardware(delivery) => {
                self.host_hardware.receive(*delivery, clock);
            }
            ComputeMessage::X3dCachePreference(toggle_message) => {
                return self
                    .x3d_cache_preference
                    .update(toggle_message, clock)
                    .map(ComputeMessage::X3dCachePreference);
            }
            ComputeMessage::CoreLoadsFetched(fetched) => {
                self.core_loads.receive(fetched, clock);
            }
            ComputeMessage::CpuBusyProcessesFetched(fetched) => {
                self.cpu_busy_processes.receive(fetched, clock);
            }
            ComputeMessage::CoreTemperaturesFetched(fetched) => {
                self.core_temperatures.receive(fetched, clock);
            }
            ComputeMessage::CacheTrafficFetched(fetched) => {
                self.cache_traffic.receive(fetched, clock);
            }
            ComputeMessage::CpuLoad(sample) => self.cpu_load.receive(sample, clock),
            ComputeMessage::CpuClock(sample) => self.cpu_clock.receive(sample, clock),
            ComputeMessage::CpuTemperature(sample) => {
                self.cpu_temperature.receive(sample, clock);
            }
            ComputeMessage::CpuPowerDraw(sample) => {
                self.cpu_power_draw.receive(sample, clock);
            }
        }
        Task::none()
    }

    pub fn interact(
        &mut self,
        interaction: ComputeInteraction,
        config: &Config,
    ) -> Task<ComputeMessage> {
        match interaction {
            ComputeInteraction::X3dCachePreferencePressed => self
                .x3d_cache_preference
                .press()
                .map(ComputeMessage::X3dCachePreference),
            ComputeInteraction::Refresh(source) => Self::refresh(
                source,
                &config.panel_menus.hardware.compute.temperature_sensors,
            ),
        }
    }

    #[must_use]
    pub fn handle_alerts(&self, locale: Locale, clock: Clock) -> NodeAlerts {
        self.cpu_temperature
            .get()
            .map(|temperature| {
                cpu_temperature_row::temperature_alert(temperature, clock, locale).node_alerts(
                    IndicatorGroupIdentity::sole(IndicatorGroupFamily::Compute),
                    locale,
                    clock,
                )
            })
            .into_iter()
            .collect()
    }

    fn cpu_load_headline(&self) -> GroupIndicator<'_> {
        self.wired_cpu_load_indicator(self.cpu_load.indicator(
            |held_snapshot| cpu_usage_indicator(held_snapshot),
            CPU_LOAD_GLYPH.into(),
        ))
        .with_headline_glyph(Phosphor::Circuitry(Weight::Regular).into())
    }

    fn refresh(source: ComputeSource, sensor: &SensorConfig) -> Task<ComputeMessage> {
        match source {
            ComputeSource::CpuLoad => first_delivery::<CpuUsage>(()).map(ComputeMessage::CpuLoad),
            ComputeSource::CpuClock => first_delivery::<CpuClock>(()).map(ComputeMessage::CpuClock),
            ComputeSource::CpuTemperature => {
                first_delivery::<Temperature>(sensor.clone()).map(ComputeMessage::CpuTemperature)
            }
            ComputeSource::CpuPowerDraw => {
                first_delivery::<CpuPower>(()).map(ComputeMessage::CpuPowerDraw)
            }
            ComputeSource::X3dCachePreference => ToggleControl::<X3dCachePreference>::refresh(())
                .map(ComputeMessage::X3dCachePreference),
        }
    }
}

#[derive(Clone, Copy)]
pub struct ComputeGroupNode<'model> {
    pub compute: &'model ComputeGroup,
    pub config: &'model Config,
    pub node_states: &'model GroupMenuState,
}

impl<'model> ComputeGroupNode<'model> {
    #[must_use]
    pub fn identity(&self) -> IndicatorGroupIdentity {
        IndicatorGroupIdentity::sole(IndicatorGroupFamily::Compute)
    }

    #[must_use]
    pub fn title(&self) -> IndicatorGroupTitle {
        IndicatorGroupTitle::fixed(IndicatorGroupFamily::Compute.title())
    }

    fn header(&self, _clock: Clock) -> IndicatorGroupHeader<'model> {
        IndicatorGroupHeader::sole(
            IndicatorGroupFamily::Compute,
            self.compute.cpu_load_headline(),
        )
    }
}

impl<'model> PanelNode<'model> for ComputeGroupNode<'model> {
    fn key(&self) -> NodeKey {
        NodeKey::Group(self.identity())
    }

    fn liveness(&self) -> Liveness {
        self.node_states.liveness(&self.key())
    }

    fn source(&self) -> Subscription<PanelMenusMessage> {
        snapshot_subscription::<CpuUsage>(())
            .map(ComputeMessage::CpuLoad)
            .map(PanelMenusMessage::from)
    }

    fn alerts(&self, clock: Clock) -> NodeAlerts {
        self.header(clock).node_alerts()
    }

    fn children(&self, clock: Clock) -> Vec<BoxedNode<'model>> {
        let group = *self;
        let compute = self.compute;
        let locale = self.config.calendar.locale;
        let headline_card_sources: Vec<BoxedNode<'model>> =
            match self.node_states.hovered_headline(&self.identity()) {
                NodeOpening::Opened => vec![Box::new(SourceNode {
                    key: NodeKey::Source {
                        owner: Box::new(self.key()),
                        source: CpuCoreLoads::NAME,
                    },
                    liveness: Liveness::Pinned,
                    subscribe: move || cpu_load_card_sources(group.config),
                })],
                NodeOpening::Closed => Vec::new(),
            };
        compute
            .cpu_load_rows()
            .into_iter()
            .map(|indicator| Box::new(CpuLoadRow { group, indicator }) as BoxedNode<'model>)
            .chain(
                compute.cpu_clock_rows().into_iter().map(|indicator| {
                    Box::new(CpuClockRow { group, indicator }) as BoxedNode<'model>
                }),
            )
            .chain(
                compute
                    .cpu_clock_limits_rows()
                    .into_iter()
                    .map(|indicator| {
                        Box::new(CpuClockLimitsRow { group, indicator }) as BoxedNode<'model>
                    }),
            )
            .chain(
                compute
                    .cpu_temperature_rows(clock, locale)
                    .into_iter()
                    .map(|indicator| {
                        Box::new(CpuTemperatureRow { group, indicator }) as BoxedNode<'model>
                    }),
            )
            .chain(compute.cpu_power_draw_rows().into_iter().map(|indicator| {
                Box::new(CpuPowerDrawRow { group, indicator }) as BoxedNode<'model>
            }))
            .chain(
                compute.cpu_model_rows().into_iter().map(|indicator| {
                    Box::new(CpuModelRow { group, indicator }) as BoxedNode<'model>
                }),
            )
            .chain(
                compute
                    .x3d_cache_preference_rows()
                    .into_iter()
                    .map(|indicator| {
                        Box::new(X3dCachePreferenceRow { group, indicator }) as BoxedNode<'model>
                    }),
            )
            .chain([
                Box::new(SourceNode {
                    key: NodeKey::Source {
                        owner: Box::new(self.key()),
                        source: CpuClock::NAME,
                    },
                    liveness: Liveness::Pinned,
                    subscribe: || {
                        snapshot_subscription::<CpuClock>(())
                            .map(ComputeMessage::CpuClock)
                            .map(PanelMenusMessage::from)
                    },
                }) as BoxedNode<'model>,
                Box::new(SourceNode {
                    key: NodeKey::Source {
                        owner: Box::new(self.key()),
                        source: CpuPower::NAME,
                    },
                    liveness: Liveness::Pinned,
                    subscribe: || {
                        snapshot_subscription::<CpuPower>(())
                            .map(ComputeMessage::CpuPowerDraw)
                            .map(PanelMenusMessage::from)
                    },
                }) as BoxedNode<'model>,
            ])
            .chain(headline_card_sources)
            .collect()
    }

    fn hover_card(&self, clock: Clock) -> Option<HoverCard> {
        self.header(clock).node_hover_card(self.node_states, clock)
    }

    fn refresh(&self, clock: Clock) -> IndicatorRefresh {
        self.header(clock).headline_indicator.refresh
    }

    fn view(
        self: Box<Self>,
        placement: NodePlacement,
        clock: Clock,
    ) -> Element<'model, GroupEvent> {
        let group = *self;
        group.header(clock).node_view(
            move || group.children(clock),
            group.config,
            group.node_states,
            placement,
            clock,
        )
    }
}
