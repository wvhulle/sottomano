use chrono::Locale;
use sottomano_surfaces::{
    glyph_icons::phosphor::{Phosphor, Weight},
    indicator_group_identity::NodeName,
};

use self::{
    cpu_clock_limits::CpuClockLimits, cpu_frequency::CpuFrequency, cpu_identity::CpuIdentity,
    cpu_load::CpuLoad, cpu_power_draw::CpuPowerDraw, cpu_temperature::CpuTemperature,
    x3d_cache_mode::X3dCacheMode,
};
use crate::group_indicators::{
    indicator_drawing::NodeIcon,
    panel_node::{ErasedIndicator, ErasedNode, IndicatorGroup, PanelNode},
};

mod chiplet_clock_table;
mod chiplet_live_state;
mod core_grid_sections;
mod cpu_clock_limits;
mod cpu_frequency;
mod cpu_identity;
mod cpu_load;
mod cpu_power_draw;
mod cpu_temperature;
mod x3d_cache_mode;

use chiplet_live_state::ChipletLiveState;
use iced::{Subscription, Task};
use sottomano_surfaces::{
    background_runtime::{background_work::snapshot_subscription, clock::Clock},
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

use crate::group_indicators::{
    panel_node::NodeAlerts,
    subscribed_snapshot::SubscribedSnapshot,
    toggle_control::{ToggleControl, ToggleMessage},
};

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

    pub fn interact(&mut self, interaction: ComputeInteraction) -> Task<ComputeMessage> {
        match interaction {
            ComputeInteraction::X3dCachePreferencePressed => self
                .x3d_cache_preference
                .press()
                .map(ComputeMessage::X3dCachePreference),
        }
    }

    #[must_use]
    pub fn handle_alerts(&self, locale: Locale, clock: Clock) -> NodeAlerts {
        self.cpu_temperature
            .get()
            .map(|temperature| {
                cpu_temperature::temperature_alert(temperature, clock, locale).node_alerts(
                    IndicatorGroupIdentity::sole(IndicatorGroupFamily::Compute),
                    locale,
                    clock,
                )
            })
            .into_iter()
            .collect()
    }
}

impl<'model> PanelNode<'model> for &'model ComputeGroup {
    type Message = ComputeMessage;
    type Interaction = ComputeInteraction;
    type Child = ErasedNode<'model>;

    fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::Compute.title())
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::Circuitry(Weight::Regular).into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<ErasedNode<'model>> {
        let compute = *self;
        vec![
            ErasedIndicator(CpuLoad { compute }).into(),
            ErasedIndicator(CpuFrequency { compute }).into(),
            ErasedIndicator(CpuClockLimits { compute }).into(),
            ErasedIndicator(CpuTemperature { compute }).into(),
            ErasedIndicator(CpuPowerDraw { compute }).into(),
            ErasedIndicator(CpuIdentity { compute }).into(),
            ErasedIndicator(X3dCacheMode { compute }).into(),
        ]
    }
}

impl<'model> IndicatorGroup<'model> for &'model ComputeGroup {
    type Headline = ErasedIndicator<CpuLoad<'model>>;

    fn identity(&self) -> IndicatorGroupIdentity {
        IndicatorGroupIdentity::sole(IndicatorGroupFamily::Compute)
    }

    fn headline(&self) -> ErasedIndicator<CpuLoad<'model>> {
        ErasedIndicator(CpuLoad { compute: self })
    }
}
