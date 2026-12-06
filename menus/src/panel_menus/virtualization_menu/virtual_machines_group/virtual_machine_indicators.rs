use std::borrow::Cow;

use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        MouseGesture,
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    shell_theme::status_look::{Activity, StatusLook},
};
use sottomano_system_readings::qemu_virtual_machines::{
    qemu_command_line_arguments::{
        ForwardedGuestPort, GuestDisplay, NixosSystemClosure, QmpSocketAccess,
    },
    qmp_monitor_events::GuestRunState,
    running_virtual_machines::{
        GuestPowerControl, LaunchContext, RunningVirtualMachine, VirtualMachineOrigin,
    },
};
use sottomano_toml_config::Config;

use super::{
    FOCUS_WINDOW_HINT, POWER_OFF_HINT, POWER_ON_HINT, VirtualMachinesInteraction,
    VirtualMachinesMessage,
};
use crate::group_indicators::{
    indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutBadge, ReadoutGauge, ReadoutLabel},
    panel_node::{Held, Indicator, PanelNode, Press},
    process_usage_cells::{approximate_memory_text, cpu_share_quantity, uptime_entry},
    toggle_control::SwitchPosition,
};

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

fn run_state_text(run_state: GuestRunState) -> Option<&'static str> {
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

pub(super) struct VirtualMachineIndicator<'view> {
    pub(super) machine: &'view RunningVirtualMachine,
}

impl VirtualMachineIndicator<'_> {
    fn configuration_entries(&self, clock: Clock) -> Vec<LabeledValue> {
        let machine = self.machine;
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
            machine.launch.forwarded_ports.iter().map(|forwarded_port| {
                LabeledValue::new("Port", forwarded_port_text(forwarded_port))
            }),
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
}

pub(super) struct InactiveDomainIndicator<'view> {
    pub(super) domain_name: &'view str,
}

impl InactiveDomainIndicator<'_> {
    pub(super) fn hover_card() -> Vec<Section> {
        vec![Section::new(
            "Machine",
            dictionary_table([
                LabeledValue::new(
                    "Origin",
                    origin_text(&VirtualMachineOrigin::LibvirtDomain).into_owned(),
                ),
                LabeledValue::new("State", "shut off"),
            ]),
        )]
    }
}

impl VirtualMachineIndicator<'_> {
    pub(super) fn hover_card(&self, clock: Clock) -> Vec<Section> {
        vec![Section::new(
            "Machine",
            dictionary_table(self.configuration_entries(clock)),
        )]
    }
}

impl<'model> PanelNode<'model> for VirtualMachineIndicator<'model> {
    type Message = VirtualMachinesMessage;
    type Interaction = VirtualMachinesInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        let machine = self.machine;
        let name = match &machine.launch_context {
            LaunchContext::Named(launch_context) => format!(
                "{} from {launch_context} pid {}",
                machine.launch.machine_name, machine.pid
            ),
            LaunchContext::Unidentified => {
                format!("{} pid {}", machine.launch.machine_name, machine.pid)
            }
        };
        NodeName::Named(Cow::from(name))
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        let glyph: IconGlyph = Phosphor::DesktopTower(Weight::Regular).into();
        NodeIcon::Glyph(glyph)
    }

    fn status(&self) -> StatusLook {
        let machine = self.machine;
        let state = match machine.run_state {
            GuestRunState::Running | GuestRunState::Unreported => StatusLook::default(),
            GuestRunState::Paused => StatusLook {
                activity: Activity::Off,
                ..StatusLook::default()
            },
            GuestRunState::ShuttingDown => StatusLook {
                activity: Activity::Pending,
                ..StatusLook::default()
            },
        };
        let status_look: StatusLook = state;
        status_look
    }

    fn children(&self, _config: &'model Config, clock: Clock) -> Vec<Section> {
        self.hover_card(clock)
    }
}

impl<'model> Indicator<'model> for VirtualMachineIndicator<'model> {
    type Reading = ();

    fn reading(&self) -> Held<'model, ()> {
        Held::Current(&())
    }

    fn readout(
        &self,
        _reading: &'model (),
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        let machine = self.machine;
        let label = match run_state_text(machine.run_state) {
            Some(text) => ReadoutLabel::Labeled(text.to_owned()),
            None => ReadoutLabel::Unlabeled,
        };
        IndicatorReadout {
            label,
            gauge: ReadoutGauge::Ungauged,
            badge: ReadoutBadge::Unbadged,
        }
    }

    fn pressed(
        &self,
        _reading: &'model (),
        _config: &'model Config,
        gesture: MouseGesture,
    ) -> Press<'model, VirtualMachinesInteraction> {
        let machine = self.machine;
        match (gesture, &machine.launch.display, &machine.power_control) {
            (MouseGesture::RightClick, GuestDisplay::Windowed, _) => Press::Does {
                does: FOCUS_WINDOW_HINT,
                interaction: VirtualMachinesInteraction::FocusWindow(machine.pid),
            },
            (MouseGesture::LeftClick, _, power_control @ GuestPowerControl::LibvirtDomain(_)) => {
                Press::Switches {
                    position: SwitchPosition::On,
                    does: POWER_OFF_HINT,
                    interaction: VirtualMachinesInteraction::PowerOff(power_control.clone()),
                }
            }
            (MouseGesture::LeftClick, _, power_control @ GuestPowerControl::QmpSocket(_)) => {
                Press::Stops {
                    does: POWER_OFF_HINT,
                    interaction: VirtualMachinesInteraction::PowerOff(power_control.clone()),
                }
            }
            _ => Press::Inert,
        }
    }
}

impl<'model> PanelNode<'model> for InactiveDomainIndicator<'model> {
    type Message = VirtualMachinesMessage;
    type Interaction = VirtualMachinesInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::Named(Cow::from(self.domain_name.to_owned()))
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        let glyph: IconGlyph = Phosphor::DesktopTower(Weight::Regular).into();
        NodeIcon::Glyph(glyph)
    }

    fn status(&self) -> StatusLook {
        StatusLook {
            activity: Activity::Off,
            ..StatusLook::default()
        }
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        Self::hover_card()
    }
}

impl<'model> Indicator<'model> for InactiveDomainIndicator<'model> {
    type Reading = ();

    fn reading(&self) -> Held<'model, ()> {
        Held::Current(&())
    }

    fn readout(
        &self,
        _reading: &'model (),
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        IndicatorReadout {
            label: ReadoutLabel::Labeled("shut off".to_owned()),
            gauge: ReadoutGauge::Ungauged,
            badge: ReadoutBadge::Unbadged,
        }
    }

    fn pressed(
        &self,
        _reading: &'model (),
        _config: &'model Config,
        gesture: MouseGesture,
    ) -> Press<'model, VirtualMachinesInteraction> {
        match gesture {
            MouseGesture::LeftClick => Press::Switches {
                position: SwitchPosition::Off,
                does: POWER_ON_HINT,
                interaction: VirtualMachinesInteraction::PowerOn(self.domain_name.to_owned()),
            },
            MouseGesture::MiddleClick | MouseGesture::RightClick | MouseGesture::Scroll => {
                Press::Inert
            }
        }
    }
}
