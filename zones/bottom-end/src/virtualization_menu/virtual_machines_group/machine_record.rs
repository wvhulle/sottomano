use std::borrow::Cow;

use sottomano_panel_nodes::group_indicators::process_usage_cells::{
    approximate_memory_text, cpu_share_quantity, uptime_entry,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::{
        hover_card_body::{Section, SectionBody, dictionary_table},
        latest_source_value::LatestSourceValue,
        value_cells::LabeledValue,
    },
    shell_theme::status_look::{Activity, StatusLook},
};
use sottomano_system_readings::qemu_virtual_machines::{
    qemu_command_line_arguments::{ForwardedGuestPort, NixosSystemClosure, QmpSocketAccess},
    qmp_monitor_events::GuestRunState,
    running_virtual_machines::{
        GuestPowerControl, LaunchContext, RunningVirtualMachine, VirtualMachineOrigin,
        VirtualMachinesReadoutSource,
    },
};

use crate::virtualization_menu::row_power::RowPower;

fn origin_text(origin: &VirtualMachineOrigin) -> Cow<'static, str> {
    match origin {
        VirtualMachineOrigin::SessionUser => "started by you".into(),
        VirtualMachineOrigin::NixosTestBuild => "NixOS test in a nix build".into(),
        VirtualMachineOrigin::LibvirtDomain => "libvirt domain".into(),
        VirtualMachineOrigin::OtherAccount(account_name) => {
            format!("started by {account_name}").into()
        }
    }
}

pub(super) fn run_state_text(run_state: GuestRunState) -> Option<&'static str> {
    match run_state {
        GuestRunState::Running | GuestRunState::Unreported => None,
        GuestRunState::Paused => Some("paused"),
        GuestRunState::ShuttingDown => Some("shutting down"),
    }
}

fn forwarded_port_text(forwarded_port: &ForwardedGuestPort) -> String {
    format!(
        "{} {} → {}",
        forwarded_port.protocol, forwarded_port.host_port, forwarded_port.guest_port
    )
}

fn power_control_text(power_control: &GuestPowerControl) -> &'static str {
    match power_control {
        GuestPowerControl::QmpSocket(_) => "QMP",
        GuestPowerControl::LibvirtDomain(_) => "libvirt",
        GuestPowerControl::Unavailable => "unavailable",
    }
}

fn qmp_socket_text(machine: &RunningVirtualMachine) -> Option<String> {
    match (&machine.launch.qmp_socket, &machine.power_control) {
        (QmpSocketAccess::UnixSocket(socket_path), GuestPowerControl::QmpSocket(_)) => {
            Some(socket_path.display().to_string())
        }
        (QmpSocketAccess::UnixSocket(socket_path), _) => {
            Some(format!("{} (not reachable)", socket_path.display()))
        }
        (QmpSocketAccess::NotConfigured, _) => None,
    }
}

fn configuration_entries(machine: &RunningVirtualMachine, clock: Clock) -> Vec<LabeledValue> {
    let mut entries = vec![LabeledValue::new(
        "Origin",
        origin_text(&machine.origin).into_owned(),
    )];
    if let LaunchContext::Named(launch_context) = &machine.launch_context {
        entries.push(LabeledValue::new("Test or project", launch_context.clone()));
    }
    if let Some(cpu_share) = cpu_share_quantity(machine.cpu_load) {
        entries.push(LabeledValue::new("CPU load", cpu_share));
    }
    entries.extend([
        LabeledValue::new(
            "Memory use",
            approximate_memory_text(machine.resident_memory),
        ),
        LabeledValue::new("Cores", machine.launch.guest_cores.to_string()),
        LabeledValue::new("Guest memory", machine.launch.guest_memory.to_string()),
    ]);
    if let NixosSystemClosure::Named(system_name) = &machine.launch.nixos_system {
        entries.push(LabeledValue::new("NixOS system", system_name.clone()));
    }
    entries.extend(
        machine
            .launch
            .disk_images
            .iter()
            .map(|disk_image| LabeledValue::new("Disk", disk_image.display().to_string())),
    );
    entries.extend(
        machine
            .launch
            .forwarded_ports
            .iter()
            .map(|forwarded_port| LabeledValue::new("Port", forwarded_port_text(forwarded_port))),
    );
    if let Some(socket_text) = qmp_socket_text(machine) {
        entries.push(LabeledValue::new("QMP", socket_text));
    }
    entries.push(LabeledValue::new(
        "Power off",
        power_control_text(&machine.power_control),
    ));
    entries.extend(uptime_entry(clock, machine.started_at));
    entries
}

#[derive(Debug, Clone)]
pub enum MachineRecord {
    Running(Box<RunningVirtualMachine>),
    Inactive(String),
}

impl MachineRecord {
    #[must_use]
    pub fn name(&self) -> String {
        match self {
            MachineRecord::Running(machine) => match &machine.launch_context {
                LaunchContext::Named(launch_context) => format!(
                    "{} from {launch_context} pid {}",
                    machine.launch.machine_name, machine.pid
                ),
                LaunchContext::Unidentified => {
                    format!("{} pid {}", machine.launch.machine_name, machine.pid)
                }
            },
            MachineRecord::Inactive(domain_name) => domain_name.clone(),
        }
    }

    pub(super) fn look(&self) -> StatusLook {
        match self {
            MachineRecord::Running(machine) => match machine.run_state {
                GuestRunState::Running | GuestRunState::Unreported => StatusLook::default(),
                GuestRunState::Paused => StatusLook {
                    activity: Activity::Off,
                    ..StatusLook::default()
                },
                GuestRunState::ShuttingDown => StatusLook {
                    activity: Activity::Pending,
                    ..StatusLook::default()
                },
            },
            MachineRecord::Inactive(_) => StatusLook {
                activity: Activity::Off,
                ..StatusLook::default()
            },
        }
    }

    pub(super) fn power(&self) -> RowPower<MachinePowerRequest> {
        match self {
            MachineRecord::Running(machine) => match &machine.power_control {
                power_control @ GuestPowerControl::LibvirtDomain(_) => {
                    RowPower::SwitchedOn(MachinePowerRequest::PowerOff(power_control.clone()))
                }
                power_control @ GuestPowerControl::QmpSocket(_) => {
                    RowPower::Stoppable(MachinePowerRequest::PowerOff(power_control.clone()))
                }
                GuestPowerControl::Unavailable => RowPower::Unpowered,
            },
            MachineRecord::Inactive(domain_name) => {
                RowPower::SwitchedOff(MachinePowerRequest::PowerOn(domain_name.clone()))
            }
        }
    }

    pub(super) fn sections(
        &self,
        readout: &LatestSourceValue<VirtualMachinesReadoutSource>,
        clock: Clock,
    ) -> Vec<Section> {
        match self {
            MachineRecord::Running(machine) => vec![readout.titled_section("Machine", |_| {
                SectionBody::from(dictionary_table(configuration_entries(machine, clock)))
            })],
            MachineRecord::Inactive(_) => vec![readout.titled_section("Machine", |_| {
                SectionBody::from(dictionary_table([
                    LabeledValue::new(
                        "Origin",
                        origin_text(&VirtualMachineOrigin::LibvirtDomain).into_owned(),
                    ),
                    LabeledValue::new("State", "shut off"),
                ]))
            })],
        }
    }
}

#[derive(Debug, Clone)]
pub enum MachinePowerRequest {
    PowerOff(GuestPowerControl),
    PowerOn(String),
}
