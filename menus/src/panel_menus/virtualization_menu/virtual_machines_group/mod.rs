use std::marker::PhantomData;

use iced::{Subscription, Task};
use sottomano_surfaces::{
    background_runtime::{background_work::snapshot_subscription, clock::Clock},
    glyph_icons::phosphor::{Phosphor, Weight},
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    shell_theme::status_look::StatusLook,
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
    qemu_virtual_machines::running_virtual_machines::{GuestPowerControl, VirtualMachinesReadout},
    system_protocol_clients::dbus_desktop_buses::DesktopBuses,
};
use sottomano_toml_config::Config;

use crate::{
    group_indicators::{
        app_window_focus::AppWindowFocus,
        glyph_headline::GlyphHeadline,
        indicator_drawing::NodeIcon,
        panel_node::{ErasedIndicator, ErasedNode, IndicatorGroup, PanelNode, Refresh},
        source_placeholder::SourcePlaceholder,
        subscribed_snapshot::SubscribedSnapshot,
    },
    panel_menus::menu_update::{MenuUpdate, ShellRequest},
};

mod virtual_machine_indicators;

use self::virtual_machine_indicators::{InactiveDomainIndicator, VirtualMachineIndicator};

pub(super) const FOCUS_WINDOW_HINT: &str = "Focus its window";
pub(super) const POWER_OFF_HINT: &str = "Power off";
pub(super) const POWER_ON_HINT: &str = "Power on";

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
}

impl<'model> PanelNode<'model> for &'model VirtualMachinesGroup {
    type Message = VirtualMachinesMessage;
    type Interaction = VirtualMachinesInteraction;
    type Child = ErasedNode<'model>;

    fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::VirtualMachines.title())
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::Browsers(Weight::Regular).into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<ErasedNode<'model>> {
        let Some(readout) = self.readout.get() else {
            return vec![
                ErasedIndicator(SourcePlaceholder {
                    snapshot: &self.readout,
                    glyph: Phosphor::Browsers(Weight::Regular).into(),
                    refresh: Refresh::Unrefreshable,
                    source: PhantomData,
                })
                .into(),
            ];
        };
        readout
            .machines
            .iter()
            .map(|machine| ErasedIndicator(VirtualMachineIndicator { machine }).into())
            .chain(
                readout.inactive_domains.iter().map(|domain_name| {
                    ErasedIndicator(InactiveDomainIndicator { domain_name }).into()
                }),
            )
            .collect()
    }
}

impl<'model> IndicatorGroup<'model> for &'model VirtualMachinesGroup {
    type Headline = ErasedIndicator<GlyphHeadline>;

    fn identity(&self) -> IndicatorGroupIdentity {
        IndicatorGroupIdentity::sole(IndicatorGroupFamily::VirtualMachines)
    }

    fn headline(&self) -> ErasedIndicator<GlyphHeadline> {
        ErasedIndicator(GlyphHeadline {
            name: NodeName::fixed(IndicatorGroupFamily::VirtualMachines.title()),
            status: StatusLook::default(),
        })
    }
}
