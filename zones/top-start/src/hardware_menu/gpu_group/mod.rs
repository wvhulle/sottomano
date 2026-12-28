use std::collections::BTreeMap;

use sottomano_panel_nodes::group_indicators::node_tree::{
    KeyedGroupMessage, MenuGroup, NodeAction, NodeStateMessage, RestoredStates,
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

mod gpu_card;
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
        let Some(discovery) = self.gpu_discovery.get() else {
            return NodeAction::None;
        };
        self.groups.retain(|key, _group| match key {
            HardwareGroupKey::Gpu(bus) => discovery.gpus.iter().any(|gpu| gpu.bus == *bus),
            HardwareGroupKey::Power | HardwareGroupKey::Compute | HardwareGroupKey::MemoryBoard => {
                true
            }
        });
        let fresh_cards: BTreeMap<HardwareGroupKey, Box<dyn MenuGroup<HardwareMenu>>> = discovery
            .gpus
            .iter()
            .map(|gpu| (HardwareGroupKey::Gpu(gpu.bus.clone()), gpu))
            .filter(|(key, _gpu)| !self.groups.contains_key(key))
            .map(|(key, gpu)| {
                let card: Box<dyn MenuGroup<HardwareMenu>> = Box::new(GpuCard::new(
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
                ));
                (key, card)
            })
            .collect();
        let fresh_keys: Vec<HardwareGroupKey> = fresh_cards.keys().cloned().collect();
        self.groups.extend(fresh_cards);
        let input = HardwareInput {
            host_hardware: &self.host_hardware,
            gpu_discovery: &self.gpu_discovery,
        };
        let stored = &self.stored;
        self.groups
            .iter_mut()
            .filter(|(key, _group)| matches!(key, HardwareGroupKey::Gpu(_)))
            .map(|(key, group)| {
                let renamed = group.menu_reading_changed(key.clone(), input, config, clock);
                let restored = match stored {
                    RestoredStates::Restored(stored) if fresh_keys.contains(key) => group
                        .state_changed(
                            key.clone(),
                            NodeStateMessage::Restore(stored.clone()),
                            input,
                            config,
                            clock,
                        ),
                    RestoredStates::Restored(_) | RestoredStates::Unrestored => NodeAction::None,
                };
                NodeAction::Batch(vec![renamed, restored])
            })
            .collect()
    }
}
