use std::{path::PathBuf, time::Duration};

use bytesize::ByteSize;
use sottomano_bottom_end_zone::{
    BottomEndMessage,
    virtualization_menu::{
        menu_routing::VirtualizationMenuMessage, vmware_machines_group::VmwareMachinesMessage,
    },
};
use sottomano_panel_menus::{
    panel_bars::bottom_bar::BottomBarMessage, panel_menus::menu_routing::PanelMenusMessage,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    indicator_group_key::IndicatorGroupFamily,
    menu_handles::{menu_paths::MenuPath, zone_menu_keys::BottomEndMenuKey},
};
use sottomano_system_ids::ProcessId;
use sottomano_system_readings::{
    guest_machine_sizing::{GuestCoreCount, GuestMemorySize},
    vmware_machines::{VmwareGuestOs, VmwareMachine, VmwareMachineListing},
};
use sottomano_toml_config::screen_edges::Position;

use crate::showcased_group::{MenuSeed, ShowcasedGroup};

pub const HOVERED_MACHINE_PID: ProcessId = ProcessId::known(63_118);

#[must_use]
pub fn seed(clock: Clock) -> MenuSeed {
    MenuSeed {
        topic: MenuPath::from(BottomEndMenuKey::Virtualization),
        position: Position::Top,
        families: vec![IndicatorGroupFamily::VmwareMachines],
        messages: [VmwareMachinesMessage::Detail(Ok(vec![VmwareMachine {
            listing: VmwareMachineListing {
                pid: HOVERED_MACHINE_PID,
                machine_name: "Ubuntu 26.04".to_owned(),
                configuration_file: PathBuf::from("/home/user/vmware/Ubuntu/Ubuntu.vmx"),
            },
            guest_os: VmwareGuestOs::Declared("ubuntu-64".to_owned()),
            guest_memory: GuestMemorySize::Configured(ByteSize::gib(4)),
            guest_cores: GuestCoreCount::Configured(2),
            started_at: clock.wall - Duration::from_mins(22),
            memory_in_use: ByteSize::mib(4_310),
        }]))]
        .into_iter()
        .map(|message| {
            PanelMenusMessage::Bottom(BottomBarMessage::End(BottomEndMessage::Virtualization(
                VirtualizationMenuMessage::VmwareMachines(message),
            )))
        })
        .collect(),
    }
}

pub fn group(config: &sottomano_toml_config::Config, clock: Clock) -> ShowcasedGroup {
    ShowcasedGroup::seeded(seed(clock), config, clock)
}
