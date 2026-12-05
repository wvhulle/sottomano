use chrono::Locale;
use sottomano_surfaces::glyph_icons::phosphor::{Phosphor, Weight};

use crate::group_indicators::group_indicator::GroupIndicator;

mod chiplet_clock_table;
mod chiplet_live_state;
mod core_grid_sections;
mod cpu_clock_indicator;
mod cpu_clock_limits_indicator;
mod cpu_load_indicator;
mod cpu_model_indicator;
mod cpu_power_draw_indicator;
mod cpu_temperature_indicator;
pub(crate) mod x3d_cache_preference_indicator;

use chiplet_live_state::ChipletLiveState;
use cpu_load_indicator::{CPU_LOAD_GLYPH, cpu_usage_indicator};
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
        indicator_group_content::IndicatorGroupContent,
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
    pub fn group_content(&self, clock: Clock, locale: Locale) -> IndicatorGroupContent<'_> {
        IndicatorGroupContent::expandable(
            IndicatorGroupFamily::Compute,
            self.cpu_load_headline(),
            move || {
                [
                    self.cpu_load_rows(),
                    self.cpu_clock_rows(),
                    self.cpu_clock_limits_rows(),
                    self.cpu_temperature_rows(clock, locale),
                    self.cpu_power_draw_rows(),
                    self.cpu_model_rows(),
                    self.x3d_cache_preference_rows(),
                ]
                .into_iter()
                .flatten()
                .collect()
            },
        )
        .with_sources(|_| {
            snapshot_subscription::<CpuUsage>(())
                .map(ComputeMessage::CpuLoad)
                .map(PanelMenusMessage::from)
        })
        .with_row_sources(|_| {
            Subscription::batch([
                snapshot_subscription::<CpuClock>(()).map(ComputeMessage::CpuClock),
                snapshot_subscription::<CpuPower>(()).map(ComputeMessage::CpuPowerDraw),
            ])
            .map(PanelMenusMessage::from)
        })
    }

    #[must_use]
    pub fn handle_alerts(&self, locale: Locale, clock: Clock) -> NodeAlerts {
        self.cpu_temperature
            .get()
            .map(|temperature| {
                cpu_temperature_indicator::temperature_alert(temperature, clock, locale)
                    .node_alerts(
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
