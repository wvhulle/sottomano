use sottomano_panel_nodes::group_indicators::process_usage_cells::{
    approximate_memory_text, uptime_entry,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock, hover_cards::value_cells::LabeledValue,
};
use sottomano_system_readings::{
    guest_machine_sizing::{GuestCoreCount, GuestMemorySize},
    microvm_guests::{
        EnclosingUnit, MicrovmGuest, MicrovmGuestListing, MicrovmUnit,
        hypervisor_command_lines::{GuestKernelImage, HypervisorApiSocket},
    },
};

#[derive(Debug, Clone)]
pub enum ManagedGuest {
    Running(Box<MicrovmGuest>),
    NotRunning,
}

#[derive(Debug, Clone)]
pub enum MicrovmRecord {
    Unit {
        unit: MicrovmUnit,
        managed_guest: ManagedGuest,
    },
    Guest(Box<MicrovmGuest>),
    Listed(MicrovmGuestListing),
}

impl MicrovmRecord {
    #[must_use]
    pub fn name(&self) -> String {
        match self {
            MicrovmRecord::Unit { unit, .. } => unit.instance_name.clone(),
            MicrovmRecord::Guest(machine) => machine.listing.machine_name.clone(),
            MicrovmRecord::Listed(listing) => listing.machine_name.clone(),
        }
    }

    pub(super) fn running_guest(&self) -> Option<&MicrovmGuest> {
        match self {
            MicrovmRecord::Unit {
                managed_guest: ManagedGuest::Running(machine),
                ..
            }
            | MicrovmRecord::Guest(machine) => Some(machine),
            MicrovmRecord::Unit {
                managed_guest: ManagedGuest::NotRunning,
                ..
            }
            | MicrovmRecord::Listed(_) => None,
        }
    }
}

pub fn guest_entries(machine: &MicrovmGuest, clock: Clock) -> Vec<LabeledValue> {
    let mut detail_entries = vec![
        LabeledValue::new("Hypervisor", machine.hypervisor.product_name()),
        LabeledValue::new("Memory use", approximate_memory_text(machine.memory_in_use)),
    ];
    if let GuestMemorySize::Configured(guest_memory) = machine.launch.guest_memory {
        detail_entries.push(LabeledValue::new("Guest memory", guest_memory.to_string()));
    }
    if let GuestCoreCount::Configured(guest_cores) = machine.launch.guest_cores {
        detail_entries.push(LabeledValue::new("Cores", guest_cores.to_string()));
    }
    detail_entries.extend(uptime_entry(clock, machine.started_at));
    if let EnclosingUnit::Service(unit_name) = &machine.enclosing_unit {
        detail_entries.push(LabeledValue::new("Unit", unit_name.clone()));
    }
    if let GuestKernelImage::Booted(kernel) = &machine.launch.kernel {
        detail_entries.push(LabeledValue::new("Kernel", kernel.display().to_string()));
    }
    if let HypervisorApiSocket::Listening(api_socket) = &machine.launch.api_socket {
        detail_entries.push(LabeledValue::new(
            "API socket",
            api_socket.display().to_string(),
        ));
    }
    detail_entries.push(LabeledValue::new("PID", machine.listing.pid.to_string()));
    detail_entries
}
