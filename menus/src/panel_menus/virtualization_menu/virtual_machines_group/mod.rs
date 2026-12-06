mod virtual_machine_row;
use iced::{Element, Subscription, Task};
use sottomano_surfaces::{
    background_runtime::{background_work::snapshot_subscription, clock::Clock},
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::hover_card_body::hover_card_source_delivery::HoverCard,
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, IndicatorGroupTitle},
};
use sottomano_system_commands::{
    qemu_virtual_machines::libvirt_domain_shutdown::{
        request_libvirt_shutdown, request_libvirt_start, request_qmp_powerdown,
    },
    sink_write_errors::GuestPowerError,
};
use sottomano_system_readings::{
    SnapshotDelivery,
    desktop_windows_apps::window_edge_placement::WindowOwner,
    qemu_virtual_machines::{
        qemu_command_line_arguments::GuestDisplay,
        running_virtual_machines::{
            GuestPowerControl, RunningVirtualMachine, VirtualMachinesReadout,
        },
    },
    system_protocol_clients::dbus_desktop_buses::DesktopBuses,
};
use sottomano_toml_config::Config;

use self::virtual_machine_row::VirtualMachineRow;
use crate::{
    group_indicators::{
        app_window_focus::AppWindowFocus,
        group_indicator::{GroupIndicator, IndicatorRefresh},
        indicator_group_content::{GroupEvent, IndicatorGroupHeader},
        panel_node::{
            BoxedNode, Liveness, NodeAlerts, NodeKey, NodeOpening, NodePlacement, PanelNode,
        },
        subscribed_snapshot::SubscribedSnapshot,
        toggle_control::SwitchPosition,
    },
    group_menus::group_menu_state::GroupMenuState,
    panel_menus::menu_update::{MenuUpdate, ShellRequest},
};

mod virtual_machine_indicators;

use self::virtual_machine_indicators::{InactiveDomainIndicator, VirtualMachineIndicator};

const FOCUS_WINDOW_HINT: &str = "Focus its window";
const POWER_OFF_HINT: &str = "Power off";
const POWER_ON_HINT: &str = "Power on";

#[derive(Default)]
pub struct VirtualMachinesGroup {
    readout: SubscribedSnapshot<VirtualMachinesReadout>,
}

#[derive(Debug)]
pub enum VirtualMachinesMessage {
    Machines(SnapshotDelivery<VirtualMachinesReadout>),
    WindowNotFound(i32),
    PowerChangeAccepted(String),
    PowerChangeRefused(GuestPowerError),
}

#[derive(Debug, Clone)]
pub enum VirtualMachinesInteraction {
    FocusWindow(i32),
    PowerOff(GuestPowerControl),
    PowerOn(String),
}

fn power_off_task(power_control: GuestPowerControl) -> Task<VirtualMachinesMessage> {
    match power_control {
        GuestPowerControl::QmpSocket(socket_path) => Task::perform(
            async move {
                let target_label = socket_path.display().to_string();
                request_qmp_powerdown(&socket_path)
                    .await
                    .map(|()| target_label)
            },
            |shutdown| match shutdown {
                Ok(target_label) => VirtualMachinesMessage::PowerChangeAccepted(target_label),
                Err(failure) => VirtualMachinesMessage::PowerChangeRefused(failure),
            },
        ),
        GuestPowerControl::LibvirtDomain(domain_name) => Task::perform(
            async move {
                request_libvirt_shutdown(domain_name.clone())
                    .await
                    .map(|()| domain_name)
            },
            |shutdown| match shutdown {
                Ok(domain_name) => VirtualMachinesMessage::PowerChangeAccepted(domain_name),
                Err(failure) => VirtualMachinesMessage::PowerChangeRefused(failure),
            },
        ),
        GuestPowerControl::Unavailable => Task::none(),
    }
}

fn power_on_task(domain_name: String) -> Task<VirtualMachinesMessage> {
    Task::perform(
        async move {
            request_libvirt_start(domain_name.clone())
                .await
                .map(|()| domain_name)
        },
        |start| match start {
            Ok(domain_name) => VirtualMachinesMessage::PowerChangeAccepted(domain_name),
            Err(failure) => VirtualMachinesMessage::PowerChangeRefused(failure),
        },
    )
}

impl VirtualMachinesGroup {
    pub fn subscription(buses: &DesktopBuses) -> Subscription<VirtualMachinesMessage> {
        snapshot_subscription::<VirtualMachinesReadout>(buses.clone())
            .map(VirtualMachinesMessage::Machines)
    }

    pub fn update(
        &mut self,
        message: VirtualMachinesMessage,
        clock: Clock,
    ) -> MenuUpdate<VirtualMachinesMessage> {
        match message {
            VirtualMachinesMessage::Machines(delivery) => {
                self.readout.receive(delivery, clock);
                Task::none().into()
            }
            VirtualMachinesMessage::WindowNotFound(pid) => {
                tracing::debug!("virtual machine {pid} has no window");
                Task::none().into()
            }
            VirtualMachinesMessage::PowerChangeAccepted(machine_label) => {
                tracing::info!(%machine_label, "virtual machine power change accepted");
                Task::none().into()
            }
            VirtualMachinesMessage::PowerChangeRefused(failure) => {
                tracing::warn!(%failure, "virtual machine power change refused");
                Task::none().into()
            }
        }
    }

    pub fn interact(
        &mut self,
        interaction: VirtualMachinesInteraction,
    ) -> MenuUpdate<VirtualMachinesMessage> {
        match interaction {
            VirtualMachinesInteraction::FocusWindow(pid) => {
                ShellRequest::FocusAppWindow(AppWindowFocus {
                    owner: WindowOwner::Process(pid.unsigned_abs()),
                    unmatched: VirtualMachinesMessage::WindowNotFound(pid),
                })
                .into()
            }
            VirtualMachinesInteraction::PowerOff(power_control) => {
                power_off_task(power_control).into()
            }
            VirtualMachinesInteraction::PowerOn(domain_name) => power_on_task(domain_name).into(),
        }
    }

    fn running_machine_indicator<'view>(
        &'view self,
        machine: &'view RunningVirtualMachine,
    ) -> GroupIndicator<'view> {
        let indicator = VirtualMachineIndicator { machine }
            .indicator()
            .with_hover_card(Box::new(move |clock| {
                self.readout
                    .hover_card_with(VirtualMachineIndicator { machine }.hover_card(clock))
            }));
        let indicator = match machine.launch.display {
            GuestDisplay::Windowed => indicator.on_right_press(
                FOCUS_WINDOW_HINT,
                VirtualMachinesInteraction::FocusWindow(machine.pid),
            ),
            GuestDisplay::Headless => indicator,
        };
        match &machine.power_control {
            GuestPowerControl::Unavailable => indicator.inert_switch(SwitchPosition::On),
            power_control @ GuestPowerControl::LibvirtDomain(_) => indicator.on_switch_press(
                SwitchPosition::On,
                POWER_OFF_HINT,
                VirtualMachinesInteraction::PowerOff(power_control.clone()),
            ),
            power_control @ GuestPowerControl::QmpSocket(_) => indicator.on_stop_press(
                POWER_OFF_HINT,
                VirtualMachinesInteraction::PowerOff(power_control.clone()),
            ),
        }
    }

    fn inactive_domain_indicator<'view>(
        &'view self,
        domain_name: &'view str,
    ) -> GroupIndicator<'view> {
        InactiveDomainIndicator { domain_name }
            .indicator()
            .with_hover_card(Box::new(|_| {
                self.readout
                    .hover_card_with(InactiveDomainIndicator::hover_card())
            }))
            .on_switch_press(
                SwitchPosition::Off,
                POWER_ON_HINT,
                VirtualMachinesInteraction::PowerOn(domain_name.to_owned()),
            )
    }
}

impl VirtualMachinesGroup {
    fn group_rows(&self) -> Vec<GroupIndicator<'_>> {
        let group_glyph = Phosphor::Browsers(Weight::Regular);
        self.readout.indicator_rows(
            |readout| {
                readout
                    .machines
                    .iter()
                    .map(|machine| self.running_machine_indicator(machine))
                    .chain(
                        readout
                            .inactive_domains
                            .iter()
                            .map(|domain_name| self.inactive_domain_indicator(domain_name)),
                    )
                    .collect()
            },
            group_glyph.into(),
        )
    }
}

#[derive(Clone, Copy)]
pub struct VirtualMachinesGroupNode<'model> {
    pub virtual_machines: &'model VirtualMachinesGroup,
    pub config: &'model Config,
    pub node_states: &'model GroupMenuState,
}

impl<'model> VirtualMachinesGroupNode<'model> {
    #[must_use]
    pub fn identity(&self) -> IndicatorGroupIdentity {
        IndicatorGroupIdentity::sole(IndicatorGroupFamily::VirtualMachines)
    }

    #[must_use]
    pub fn title(&self) -> IndicatorGroupTitle {
        IndicatorGroupTitle::fixed(IndicatorGroupFamily::VirtualMachines.title())
    }

    fn header(&self, _clock: Clock) -> IndicatorGroupHeader<'model> {
        IndicatorGroupHeader::sole(
            IndicatorGroupFamily::VirtualMachines,
            GroupIndicator::glyph_only(
                IndicatorGroupFamily::VirtualMachines.title(),
                Phosphor::Browsers(Weight::Regular).into(),
            ),
        )
    }
}

impl<'model> PanelNode<'model> for VirtualMachinesGroupNode<'model> {
    fn key(&self) -> NodeKey {
        NodeKey::Group(self.identity())
    }

    fn liveness(&self) -> Liveness {
        self.node_states.liveness(&self.key())
    }

    fn alerts(&self, clock: Clock) -> NodeAlerts {
        self.header(clock).node_alerts()
    }

    fn children(&self, clock: Clock) -> Vec<BoxedNode<'model>> {
        let group = *self;
        let headline_card_sources = match self.node_states.hovered_headline(&self.identity()) {
            NodeOpening::Opened => self.header(clock).headline_indicator.section_nodes(
                &self.key(),
                Liveness::Pinned,
                self.config,
                clock,
            ),
            NodeOpening::Closed => Vec::new(),
        };
        group
            .virtual_machines
            .group_rows()
            .into_iter()
            .map(|indicator| Box::new(VirtualMachineRow { group, indicator }) as BoxedNode<'model>)
            .chain(headline_card_sources)
            .collect()
    }

    fn hover_card(&self, clock: Clock) -> Option<HoverCard> {
        self.header(clock).node_hover_card(self.node_states, clock)
    }

    fn refresh(&self, clock: Clock) -> IndicatorRefresh {
        self.header(clock).headline_indicator.refresh
    }

    fn view(
        self: Box<Self>,
        placement: NodePlacement,
        clock: Clock,
    ) -> Element<'model, GroupEvent> {
        let group = *self;
        group.header(clock).node_view(
            move || group.children(clock),
            group.config,
            group.node_states,
            placement,
            clock,
        )
    }
}
