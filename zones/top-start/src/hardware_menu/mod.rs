use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use sottomano_panel_nodes::{
    group_indicators::node_tree::{
        BusLink, CardOffer, MenuGroup, RestoredStates, panel_node::PanelNode,
    },
    group_menus::group_menu_state::GroupMenuTopic,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::{IndicatorKey, latest_source_value::LatestSourceValue},
    menu_handles::menu_group_keys::HardwareGroupKey,
};
use sottomano_system_readings::{
    cpu_memory_compute::pci_gpu_samples::GpuDiscoverySource,
    host_machine_identity::udev_hardware_identity::HostHardwareSource,
    system_protocol_clients::dbus_desktop_buses::SystemBus,
};
use sottomano_toml_config::Config;

use self::{
    compute_group::ComputeGroup, memory_board_group::MemoryBoardGroup,
    menu_routing::HardwareMenuMessage, power_group::PowerGroup,
};

pub mod compute_group;
pub mod gpu_group;
pub mod memory_board_group;
pub mod menu_routing;
pub mod power_group;

pub struct HardwareMenu {
    pub system_bus: BusLink<SystemBus>,
    pub host_hardware: LatestSourceValue<HostHardwareSource>,
    pub gpu_discovery: LatestSourceValue<GpuDiscoverySource>,
    pub stored: RestoredStates,
    pub groups: BTreeMap<HardwareGroupKey, Box<dyn MenuGroup<HardwareMenu>>>,
}

#[derive(Clone, Copy)]
pub struct HardwareInput<'menu> {
    pub host_hardware: &'menu LatestSourceValue<HostHardwareSource>,
    pub gpu_discovery: &'menu LatestSourceValue<GpuDiscoverySource>,
}

impl Default for HardwareMenu {
    fn default() -> Self {
        let groups: [(HardwareGroupKey, Box<dyn MenuGroup<HardwareMenu>>); 3] = [
            (HardwareGroupKey::Power, Box::<PowerGroup>::default()),
            (HardwareGroupKey::Compute, Box::<ComputeGroup>::default()),
            (
                HardwareGroupKey::MemoryBoard,
                Box::<MemoryBoardGroup>::default(),
            ),
        ];
        Self {
            system_bus: BusLink::Connecting,
            host_hardware: LatestSourceValue::default(),
            gpu_discovery: LatestSourceValue::default(),
            stored: RestoredStates::Unrestored,
            groups: BTreeMap::from(groups),
        }
    }
}

impl Index<HardwareGroupKey> for HardwareMenu {
    type Output = dyn MenuGroup<HardwareMenu>;

    fn index(&self, key: HardwareGroupKey) -> &Self::Output {
        self.groups[&key].as_ref()
    }
}

impl PanelNode for HardwareMenu {
    type ChildKey = HardwareGroupKey;
    type Child = dyn MenuGroup<HardwareMenu>;
    type ChildMessage = HardwareMenuMessage;
    type ChildInput<'parent> = HardwareInput<'parent>;
    type Message = HardwareMenuMessage;

    fn child_keys(&self) -> impl Iterator<Item = HardwareGroupKey> {
        self.groups.keys().cloned()
    }
}

impl Display for HardwareMenu {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(GroupMenuTopic::Hardware.title())
    }
}

impl HardwareMenu {
    #[must_use]
    pub fn input(&self) -> HardwareInput<'_> {
        HardwareInput {
            host_hardware: &self.host_hardware,
            gpu_discovery: &self.gpu_discovery,
        }
    }

    #[must_use]
    pub fn card(&self, key: &IndicatorKey, config: &Config, clock: Clock) -> CardOffer {
        self.group_card(key, self.input(), config, clock)
    }
}
