use sottomano_panel_nodes::group_indicators::node_tree::{BusLink, CardOffer};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::{
        IndicatorKey, hover_card_body::shown_hover_card::HoverCard,
        latest_source_value::LatestSourceValue,
    },
    indicator_group_key::{IndicatorGroupFamily, NodeName},
};
use sottomano_system_readings::{
    host_machine_identity::udev_hardware_identity::HostHardwareSource,
    system_protocol_clients::dbus_desktop_buses::SystemBus,
};
use sottomano_toml_config::Config;

use self::{
    compute_group::ComputeGroup, gpu_group::GpuGroup, memory_board_group::MemoryBoardGroup,
    power_group::PowerGroup,
};

pub mod compute_group;
pub mod gpu_group;
pub mod memory_board_group;
pub mod menu_routing;
pub mod power_group;

pub struct HardwareMenu {
    pub system_bus: BusLink<SystemBus>,
    pub host_hardware: LatestSourceValue<HostHardwareSource>,
    pub power_group: PowerGroup,
    pub compute_group: ComputeGroup,
    pub memory_board_group: MemoryBoardGroup,
    pub gpu_group: GpuGroup,
}

impl Default for HardwareMenu {
    fn default() -> Self {
        Self {
            system_bus: BusLink::Connecting,
            host_hardware: LatestSourceValue::default(),
            power_group: PowerGroup::default(),
            compute_group: ComputeGroup::default(),
            memory_board_group: MemoryBoardGroup::default(),
            gpu_group: GpuGroup::default(),
        }
    }
}

impl HardwareMenu {
    #[must_use]
    pub fn card(&self, key: &IndicatorKey, config: &Config, clock: Clock) -> Option<HoverCard> {
        let group_key = &key.group;
        let row = &NodeName::Named(key.name.clone());
        let offer = match group_key.family {
            IndicatorGroupFamily::Power => self.power_group.card(config, clock, row),
            IndicatorGroupFamily::Compute => {
                self.compute_group
                    .card(&self.host_hardware, config, clock, row)
            }
            IndicatorGroupFamily::MemoryBoard => {
                self.memory_board_group
                    .card(&self.host_hardware, config, clock, row)
            }
            IndicatorGroupFamily::Gpu => self.gpu_group.card(group_key, row, config, clock),
            _ => CardOffer::NoCard,
        };
        match offer {
            CardOffer::Card(card) => Some(card),
            CardOffer::NoCard => None,
        }
    }
}
