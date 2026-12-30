use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{
    popovers::ControlledValue,
    press_actions::{MouseGesture, PressAction},
};
use iced::{Element, Task};
use sottomano_panel_nodes::{
    group_indicators::{
        app_window_focus::AppWindowFocus,
        node_tree::{
            ChildEvent, ChildState, GestureResponse, IndicatorNode, NodeAction, NodeGestures,
            PressStates, SectionNode,
            panel_node::PanelNode,
            press_states::{PressNode, PressOffer},
        },
    },
    menu_update::ShellRequest,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{SectionBody, dictionary_table},
        latest_source_value::LatestSourceValue,
    },
    shell_theme::{engaged_looks::status_glyph, themed_text::panel_text},
};
use sottomano_system_commands::{
    qemu_virtual_machines::libvirt_domain_shutdown::{
        request_libvirt_shutdown, request_libvirt_start, request_qmp_powerdown,
    },
    sink_write_errors::GuestPowerError,
};
use sottomano_system_ids::ProcessId;
use sottomano_system_readings::{
    desktop_windows_apps::window_edge_placement::WindowOwner,
    qemu_virtual_machines::{
        qemu_command_line_arguments::GuestDisplay,
        running_virtual_machines::{GuestPowerControl, VirtualMachinesReadoutSource},
    },
};
use sottomano_toml_config::Config;

use super::{
    VirtualMachinesGroup,
    machine_record::{MachinePowerRequest, MachineRecord, run_state_text},
};
use crate::virtualization_menu::guest_power::{
    GuestPower, PowerPress, PowerPressText, power_change_task, power_press_states, power_switched,
};

const MACHINE_POWER_PRESSES: &[PowerPressText] = &[
    PowerPressText {
        press: PowerPress::SwitchesOff,
        does: "Power off",
    },
    PowerPressText {
        press: PowerPress::SwitchesOn,
        does: "Power on",
    },
    PowerPressText {
        press: PowerPress::Stops,
        does: "Power off",
    },
];

#[derive(Debug, Clone)]
pub enum VirtualMachineMessage {
    Pressed,
    FocusWindow,
    WindowNotFound(ProcessId),
    PowerRefused(GuestPowerError),
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum VirtualMachineSection {
    Machine,
}

pub struct VirtualMachineIndicator {
    pub state: ChildState,
    pub record: MachineRecord,
    pub sections: BTreeMap<VirtualMachineSection, SectionNode<VirtualMachineIndicator>>,
    pub press_states: PressStates<VirtualMachineIndicator, PowerPress>,
    pub window_presses: PressStates<VirtualMachineIndicator, ()>,
}

impl VirtualMachineIndicator {
    pub(crate) fn discovered_glyph() -> IconGlyph {
        Phosphor::DesktopTower(Weight::Regular).into()
    }

    pub(crate) fn listed_sections()
    -> BTreeMap<VirtualMachineSection, SectionNode<VirtualMachineIndicator>> {
        BTreeMap::from([(
            VirtualMachineSection::Machine,
            SectionNode::<VirtualMachineIndicator>::listed(
                "Machine",
                |node, input, _config, clock| {
                    input.titled_section("Machine", |_readout| {
                        SectionBody::from(dictionary_table(node.record.entries(clock)))
                    })
                },
            ),
        )])
    }

    pub(crate) fn listed_window_presses() -> PressStates<VirtualMachineIndicator, ()> {
        PressStates {
            current: |node: &VirtualMachineIndicator, _input| match &node.record {
                MachineRecord::Running(machine)
                    if matches!(machine.launch.display, GuestDisplay::Windowed) =>
                {
                    PressOffer::Offered(())
                }
                MachineRecord::Running(_) | MachineRecord::Inactive(_) => PressOffer::Unoffered,
            },
            presses: BTreeMap::from([(
                (),
                vec![PressNode {
                    gesture: MouseGesture::RightClick,
                    does: "Focus its window",
                    respond: |_node, (), _input, _config| {
                        GestureResponse::Sends(VirtualMachineMessage::FocusWindow)
                    },
                }],
            )]),
        }
    }

    pub(crate) fn listed_presses() -> PressStates<VirtualMachineIndicator, PowerPress> {
        power_press_states(
            MACHINE_POWER_PRESSES,
            |node: &VirtualMachineIndicator, _input| node.record.power().press_offer(),
            |_node, press, _input, _config| press.response(VirtualMachineMessage::Pressed),
        )
    }
}

impl From<MachineRecord> for VirtualMachineIndicator {
    fn from(record: MachineRecord) -> Self {
        Self {
            state: ChildState::default(),
            record,
            sections: Self::listed_sections(),
            press_states: Self::listed_presses(),
            window_presses: Self::listed_window_presses(),
        }
    }
}

impl Display for VirtualMachineIndicator {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.record.name())
    }
}

impl Index<VirtualMachineSection> for VirtualMachineIndicator {
    type Output = SectionNode<VirtualMachineIndicator>;

    fn index(&self, section: VirtualMachineSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for VirtualMachineIndicator {
    type ChildKey = VirtualMachineSection;
    type Child = SectionNode<VirtualMachineIndicator>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = &'parent LatestSourceValue<VirtualMachinesReadoutSource>;
    type Message = VirtualMachineMessage;

    fn child_keys(&self) -> impl Iterator<Item = VirtualMachineSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<VirtualMachinesGroup> for VirtualMachineIndicator {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn node_glyph(&self) -> IconGlyph {
        Self::discovered_glyph()
    }

    fn icon<'node>(
        &'node self,
        _input: &'node LatestSourceValue<VirtualMachinesReadoutSource>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, VirtualMachineMessage> {
        status_glyph(
            self.node_glyph(),
            self.record.look(),
            config.theme.font.icon_size_px,
        )
    }

    fn value<'node>(
        &'node self,
        input: &'node LatestSourceValue<VirtualMachinesReadoutSource>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, VirtualMachineMessage> {
        let power_glyph = self.press_states.offered(self, input, config).power_glyph();
        let label = match &self.record {
            MachineRecord::Running(machine) => run_state_text(machine.run_state),
            MachineRecord::Inactive(_) => Some("shut off"),
        };
        match label {
            Some(text) => power_switched(
                config,
                panel_text(&config.theme.font, text).into(),
                power_glyph,
            ),
            None => ControlledValue::Uncontrolled(power_glyph.view(config)),
        }
    }

    fn gestures<'node>(
        &'node self,
        input: &'node LatestSourceValue<VirtualMachinesReadoutSource>,
        config: &'node Config,
    ) -> NodeGestures<'node, VirtualMachineMessage> {
        let power = self.press_states.offered(self, input, config);
        let window = self.window_presses.offered(self, input, config);
        NodeGestures {
            gestures: power.gestures.into_iter().chain(window.gestures).collect(),
        }
    }

    fn press_actions(&self) -> Vec<PressAction> {
        self.press_states
            .press_actions()
            .into_iter()
            .chain(self.window_presses.press_actions())
            .collect()
    }

    fn update(
        &mut self,
        message: VirtualMachineMessage,
        _input: &LatestSourceValue<VirtualMachinesReadoutSource>,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<ChildEvent<VirtualMachineMessage>> {
        match message {
            VirtualMachineMessage::Pressed => match self.record.power() {
                GuestPower::SwitchedOn(request)
                | GuestPower::SwitchedOff(request)
                | GuestPower::Stoppable(request) => {
                    NodeAction::Run(power_task(request).map(ChildEvent::Node))
                }
                GuestPower::Unpowered => NodeAction::None,
            },
            VirtualMachineMessage::FocusWindow => match &self.record {
                MachineRecord::Running(machine) => {
                    NodeAction::Shell(ShellRequest::FocusAppWindow(AppWindowFocus {
                        owner: WindowOwner::Process(machine.pid),
                        unmatched: ChildEvent::Node(VirtualMachineMessage::WindowNotFound(
                            machine.pid,
                        )),
                    }))
                }
                MachineRecord::Inactive(_) => NodeAction::None,
            },
            VirtualMachineMessage::WindowNotFound(pid) => {
                tracing::debug!(pid = %pid, "virtual machine has no window");
                NodeAction::None
            }
            VirtualMachineMessage::PowerRefused(refusal) => {
                tracing::warn!(error = %refusal, "virtual machine power change refused");
                NodeAction::None
            }
        }
    }
}

fn power_task(request: MachinePowerRequest) -> Task<VirtualMachineMessage> {
    match request {
        MachinePowerRequest::PowerOff(GuestPowerControl::QmpSocket(socket_path)) => {
            power_change_task(
                async move { request_qmp_powerdown(&socket_path).await },
                VirtualMachineMessage::PowerRefused,
            )
        }
        MachinePowerRequest::PowerOff(GuestPowerControl::LibvirtDomain(domain_name)) => {
            power_change_task(
                request_libvirt_shutdown(domain_name),
                VirtualMachineMessage::PowerRefused,
            )
        }
        MachinePowerRequest::PowerOff(GuestPowerControl::Unavailable) => Task::none(),
        MachinePowerRequest::PowerOn(domain_name) => power_change_task(
            request_libvirt_start(domain_name),
            VirtualMachineMessage::PowerRefused,
        ),
    }
}
