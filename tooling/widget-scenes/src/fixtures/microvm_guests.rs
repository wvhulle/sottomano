use std::{path::PathBuf, sync::Arc, time::Duration};

use bytesize::ByteSize;
use sottomano_bottom_end_zone::{
    BottomEndMessage,
    virtualization_menu::{
        menu_routing::VirtualizationMenuMessage, microvm_guests_group::MicrovmGuestsMessage,
    },
};
use sottomano_ctl::system_ids::ProcessId;
use sottomano_panel_menus::panel_menus::menu_routing::PanelMenusMessage;
use sottomano_panel_nodes::group_menus::group_menu_state::GroupMenuTopic;
use sottomano_surfaces::{
    background_runtime::clock::Clock, indicator_group_identity::IndicatorGroupFamily,
};
use sottomano_system_readings::{
    container_family_snapshots::FamilyDetails,
    guest_machine_sizing::{GuestCoreCount, GuestMemorySize},
    microvm_guests::{
        EnclosingUnit, MicrovmGuest, MicrovmGuestListing,
        hypervisor_command_lines::{
            GuestKernelImage, HypervisorApiSocket, HypervisorLaunch, HypervisorMachineName,
            LaunchConfigFile, MicrovmHypervisor,
        },
    },
};
use sottomano_toml_config::screen_edges::Position;

use crate::showcased_group::{MenuSeed, ShowcasedGroup};

pub const HOVERED_MICROVM_PID: i32 = 48_213;

fn ci_builder_microvm(clock: Clock) -> MicrovmGuest {
    MicrovmGuest {
        listing: MicrovmGuestListing {
            pid: ProcessId::try_from(HOVERED_MICROVM_PID).unwrap(),
            machine_name: "ci-builder".to_owned(),
        },
        hypervisor: MicrovmHypervisor::CloudHypervisor,
        enclosing_unit: EnclosingUnit::Service("microvm@ci-builder.service".to_owned()),
        launch: HypervisorLaunch {
            named_machine: HypervisorMachineName::Unnamed,
            guest_memory: GuestMemorySize::Configured(ByteSize::gib(4)),
            guest_cores: GuestCoreCount::Configured(4),
            kernel: GuestKernelImage::Booted(PathBuf::from(
                "/nix/store/9w2k1v3x-linux-6.18.4/bzImage",
            )),
            api_socket: HypervisorApiSocket::Listening(PathBuf::from(
                "/var/lib/microvms/ci-builder/ci-builder.sock",
            )),
            config_file: LaunchConfigFile::CommandLineOnly,
        },
        started_at: clock.wall - Duration::from_mins(95),
        memory_in_use: ByteSize::mib(2_630),
    }
}

fn sandbox_firecracker(clock: Clock) -> MicrovmGuest {
    MicrovmGuest {
        listing: MicrovmGuestListing {
            pid: ProcessId::try_from(51_007).unwrap(),
            machine_name: "sandbox".to_owned(),
        },
        hypervisor: MicrovmHypervisor::Firecracker,
        enclosing_unit: EnclosingUnit::Unscoped,
        launch: HypervisorLaunch {
            named_machine: HypervisorMachineName::Named("sandbox".to_owned()),
            guest_memory: GuestMemorySize::Configured(ByteSize::mib(256)),
            guest_cores: GuestCoreCount::Configured(1),
            kernel: GuestKernelImage::Booted(PathBuf::from("/srv/firecracker/vmlinux")),
            api_socket: HypervisorApiSocket::Listening(PathBuf::from(
                "/run/user/1000/firecracker/sandbox.sock",
            )),
            config_file: LaunchConfigFile::Given(PathBuf::from("/srv/firecracker/sandbox.json")),
        },
        started_at: clock.wall - Duration::from_mins(7),
        memory_in_use: ByteSize::mib(141),
    }
}

#[must_use]
pub fn seed(clock: Clock) -> MenuSeed {
    MenuSeed {
        topic: GroupMenuTopic::Virtualization,
        position: Position::Top,
        families: vec![IndicatorGroupFamily::MicrovmGuests],
        messages: [MicrovmGuestsMessage::Machines(Ok(Arc::new(
            FamilyDetails {
                details: vec![ci_builder_microvm(clock), sandbox_firecracker(clock)],
            },
        )))]
        .into_iter()
        .map(|message| {
            PanelMenusMessage::BottomEnd(BottomEndMessage::Virtualization(
                VirtualizationMenuMessage::MicrovmGuests(message),
            ))
        })
        .collect(),
    }
}

pub fn group(config: &sottomano_toml_config::Config, clock: Clock) -> ShowcasedGroup {
    ShowcasedGroup::seeded(seed(clock), config, clock)
}
