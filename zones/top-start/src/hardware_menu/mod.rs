use std::{
    fmt::{self, Display, Formatter},
    ops::Index,
};

use sottomano_panel_nodes::{
    group_indicators::node_tree::{
        BusLink, CardOffer, MenuGroup, MenuGroups, panel_node::PanelNode,
    },
    group_menus::group_menu_state::GroupMenuTopic,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::{IndicatorKey, latest_source_value::LatestSourceValue},
    menu_handles::menu_group_keys::HardwareGroupKey,
};
use sottomano_system_readings::{
    host_machine_identity::udev_hardware_identity::HostHardwareSource,
    system_protocol_clients::dbus_desktop_buses::SystemBus,
};
use sottomano_toml_config::Config;

use self::{
    compute_group::ComputeGroup, gpu_group::GpuGroup, memory_board_group::MemoryBoardGroup,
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
    pub groups: MenuGroups<HardwareMenu>,
}

impl Default for HardwareMenu {
    fn default() -> Self {
        Self {
            system_bus: BusLink::Connecting,
            host_hardware: LatestSourceValue::default(),
            groups: MenuGroups::default()
                .group(HardwareGroupKey::Power, PowerGroup::default())
                .group(HardwareGroupKey::Compute, ComputeGroup::default())
                .group(HardwareGroupKey::MemoryBoard, MemoryBoardGroup::default())
                .group(HardwareGroupKey::Gpu, GpuGroup::default()),
        }
    }
}

impl Index<HardwareGroupKey> for HardwareMenu {
    type Output = dyn MenuGroup<HardwareMenu>;

    fn index(&self, key: HardwareGroupKey) -> &Self::Output {
        &self.groups[key]
    }
}

impl PanelNode for HardwareMenu {
    type ChildKey = HardwareGroupKey;
    type Child = dyn MenuGroup<HardwareMenu>;
    type ChildMessage = HardwareMenuMessage;
    type ChildInput<'parent> = &'parent LatestSourceValue<HostHardwareSource>;
    type Message = HardwareMenuMessage;

    fn child_keys(&self) -> impl Iterator<Item = HardwareGroupKey> {
        self.groups.groups.keys().copied()
    }
}

impl Display for HardwareMenu {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(GroupMenuTopic::Hardware.title())
    }
}

impl HardwareMenu {
    #[must_use]
    pub fn card(&self, key: &IndicatorKey, config: &Config, clock: Clock) -> CardOffer {
        self.groups.card(key, &self.host_hardware, config, clock)
    }
}
