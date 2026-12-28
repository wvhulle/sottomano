use sottomano_panel_nodes::group_indicators::node_tree::{
    KeyedGroupMessage, MenuGroup, NodeAction, renew_groups, settle_discovered_groups,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::latest_source_value::LatestSourceValue,
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupKey},
    menu_handles::menu_group_keys::HardwareGroupKey,
};
use sottomano_system_readings::{
    Source,
    cpu_memory_compute::pci_gpu_samples::{
        GpuDiscovery, GpuDiscoverySource, GpuRuntimePower, PciBusId,
    },
};
use sottomano_toml_config::Config;

pub use self::gpu_card::{GpuCard, GpuCardMessage};
use self::gpu_device_access::{GpuDevice, GpuDeviceAccess};
use super::{HardwareInput, HardwareMenu, menu_routing::HardwareMenuMessage};

pub(crate) mod gpu_card;
mod gpu_clock_speed;
mod gpu_device_access;
mod gpu_load;
mod gpu_memory_use;
mod gpu_power;
mod gpu_temperature;

#[derive(Debug, Clone)]
pub enum GpuMessage {
    Discovered(Result<GpuDiscovery, <GpuDiscoverySource as Source>::SourceError>),
    Instance(PciBusId, GpuCardMessage),
}

impl From<KeyedGroupMessage<HardwareGroupKey, GpuCardMessage>> for HardwareMenuMessage {
    fn from(keyed: KeyedGroupMessage<HardwareGroupKey, GpuCardMessage>) -> Self {
        match keyed.key {
            HardwareGroupKey::Gpu(bus) => {
                HardwareMenuMessage::Gpu(GpuMessage::Instance(bus, keyed.message))
            }
            HardwareGroupKey::Power | HardwareGroupKey::Compute | HardwareGroupKey::MemoryBoard => {
                unreachable!("only a GPU card sends GPU card messages")
            }
        }
    }
}

impl TryFrom<HardwareMenuMessage> for GpuCardMessage {
    type Error = HardwareMenuMessage;

    fn try_from(message: HardwareMenuMessage) -> Result<Self, HardwareMenuMessage> {
        match message {
            HardwareMenuMessage::Gpu(GpuMessage::Instance(_bus, message)) => Ok(message),
            other => Err(other),
        }
    }
}

impl HardwareMenu {
    pub(super) fn reconcile_gpu_cards(
        &mut self,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<HardwareMenuMessage> {
        let discovered = self
            .gpu_discovery
            .get()
            .into_iter()
            .flat_map(|discovery| &discovery.gpus)
            .map(|gpu| {
                (
                    HardwareGroupKey::Gpu(gpu.bus.clone()),
                    move || -> Box<dyn MenuGroup<HardwareMenu>> {
                        Box::new(GpuCard::new(
                            IndicatorGroupKey::durable(
                                IndicatorGroupFamily::Gpu,
                                gpu.bus.bus_address.clone(),
                            ),
                            GpuDevice {
                                bus: gpu.bus.clone(),
                                model: gpu.model.clone(),
                                access: match &gpu.handle {
                                    Ok(handle) => GpuDeviceAccess::Readable {
                                        handle: handle.clone(),
                                        snapshot: LatestSourceValue::default(),
                                    },
                                    Err(failure) => GpuDeviceAccess::Unreadable {
                                        handle_failure: failure.clone(),
                                    },
                                },
                                runtime_power: GpuRuntimePower::Unreported,
                            },
                        ))
                    },
                )
            });
        let fresh_keys = settle_discovered_groups(
            &mut self.groups,
            |key| matches!(key, HardwareGroupKey::Gpu(_)),
            discovered,
        );
        renew_groups(
            &mut self.groups,
            |_key| true,
            &fresh_keys,
            &self.stored,
            HardwareInput {
                host_hardware: &self.host_hardware,
                gpu_discovery: &self.gpu_discovery,
            },
            config,
            clock,
        )
    }
}
