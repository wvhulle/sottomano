use std::borrow::Cow;

use corredo::{
    popovers::{ControlledValue, MenuRow, MenuRowContent},
    press_actions::MouseGesture,
};
use iced::{Element, Task};
use sottomano_panel_nodes::{
    group_indicators::{
        app_window_focus::AppWindowFocus,
        node_tree::{
            CardedNode, DrawPlacement, GestureResponse, GroupState, IndicatorState, NodeAction,
            NodeGesture, NodeGestures, NodeStateMessage, PanelItem, PanelNode,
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
        hover_card_body::shown_hover_card::HoverCard, latest_source_value::LatestSourceValue,
    },
    indicator_group_key::NodeName,
    shell_theme::{
        engaged_looks::{glyph_looks, status_glyph},
        menu_row_metrics::menu_metrics,
        themed_text::panel_text,
    },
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

use super::machine_record::{MachinePowerRequest, MachineRecord, run_state_text};
use crate::virtualization_menu::row_power::{
    PowerHints, RowPower, power_change_task, power_switched,
};

pub struct VirtualMachineRow {
    pub record: MachineRecord,
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum VirtualMachineMessage {
    Pressed,
    FocusWindow(ProcessId),
    WindowNotFound(ProcessId),
    PowerRefused(GuestPowerError),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for VirtualMachineMessage {
    fn from(message: NodeStateMessage) -> Self {
        VirtualMachineMessage::State(message)
    }
}

const MACHINE_POWER_HINTS: PowerHints = PowerHints {
    stopping: "Power off",
    starting: "Power on",
};

fn machine_glyph() -> IconGlyph {
    Phosphor::DesktopTower(Weight::Regular).into()
}

impl VirtualMachineRow {
    #[must_use]
    pub fn icon_view<'node>(&self, config: &Config) -> Element<'node, VirtualMachineMessage> {
        status_glyph(
            machine_glyph(),
            self.record.look(),
            config.theme.font.icon_size_px,
        )
    }

    #[must_use]
    pub fn value_view<'node>(
        &self,
        config: &Config,
        readout: &LatestSourceValue<VirtualMachinesReadoutSource>,
    ) -> ControlledValue<'node, VirtualMachineMessage> {
        let power_glyph = self.gestures(config, readout).power_glyph();
        let label = match &self.record {
            MachineRecord::Running(machine) => run_state_text(machine.run_state),
            MachineRecord::Inactive(_) => Some("shut off"),
        };
        match label {
            Some(text) => power_switched(
                config,
                panel_text(&config.theme.font, text.to_owned()).into(),
                power_glyph,
            ),
            None => ControlledValue::Uncontrolled(power_glyph.view(config)),
        }
    }
}

impl PanelNode for VirtualMachineRow {
    type Message = VirtualMachineMessage;
    type FromParent<'parent> = &'parent LatestSourceValue<VirtualMachinesReadoutSource>;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, VirtualMachineMessage> {
        match placement {
            DrawPlacement::IndicatorRow(layout) | DrawPlacement::GroupRow(layout) => self
                .gestures(config, from_parent)
                .menu_row(MenuRow::new(
                    MenuRowContent::new(self.name().to_string())
                        .icon(glyph_looks(
                            machine_glyph(),
                            self.record.look(),
                            config.theme.font.icon_size_px,
                        ))
                        .controlled_value(self.value_view(config, from_parent))
                        .toggles(self.state.toggles(config)),
                ))
                .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(self.icon_view(config))
                .value(
                    self.value_view(config, from_parent)
                        .joined(config.theme.spacing.item_gap),
                )
                .pressed_by(self.gestures(config, from_parent))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => self
                .value_view(config, from_parent)
                .joined(config.theme.spacing.item_gap),
        }
    }

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        _from_parent: Self::FromParent<'node>,
    ) -> NodeGestures<'node, VirtualMachineMessage> {
        let NodeGestures {
            gestures: power_gestures,
        } = self
            .record
            .power()
            .gestures(MACHINE_POWER_HINTS, VirtualMachineMessage::Pressed);
        let focus_gestures = match &self.record {
            MachineRecord::Running(machine)
                if matches!(machine.launch.display, GuestDisplay::Windowed) =>
            {
                vec![NodeGesture {
                    gesture: MouseGesture::RightClick,
                    does: Cow::Borrowed("Focus its window"),
                    response: GestureResponse::Sends(VirtualMachineMessage::FocusWindow(
                        machine.pid,
                    )),
                }]
            }
            MachineRecord::Running(_) | MachineRecord::Inactive(_) => Vec::new(),
        };
        NodeGestures {
            gestures: power_gestures.into_iter().chain(focus_gestures).collect(),
        }
    }

    fn update(
        &mut self,
        message: VirtualMachineMessage,
        _config: &Config,
        _clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<VirtualMachineMessage> {
        match message {
            VirtualMachineMessage::Pressed => match self.record.power() {
                RowPower::SwitchedOn(request)
                | RowPower::SwitchedOff(request)
                | RowPower::Stoppable(request) => NodeAction::Run(power_task(request)),
                RowPower::Unpowered => NodeAction::None,
            },
            VirtualMachineMessage::FocusWindow(pid) => {
                NodeAction::Shell(ShellRequest::FocusAppWindow(AppWindowFocus {
                    owner: WindowOwner::Process(pid),
                    unmatched: VirtualMachineMessage::WindowNotFound(pid),
                }))
            }
            VirtualMachineMessage::WindowNotFound(pid) => {
                tracing::debug!(pid = %pid, "virtual machine has no window");
                NodeAction::None
            }
            VirtualMachineMessage::PowerRefused(refusal) => {
                tracing::warn!(error = %refusal, "virtual machine power change refused");
                NodeAction::None
            }
            VirtualMachineMessage::State(message) => self.state.update(message, parent_state),
        }
    }
}

impl CardedNode for VirtualMachineRow {
    fn name(&self) -> NodeName {
        NodeName::Named(Cow::Owned(self.record.name()))
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        self.gestures(config, from_parent)
            .hover_card(self.record.sections(from_parent, clock))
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
