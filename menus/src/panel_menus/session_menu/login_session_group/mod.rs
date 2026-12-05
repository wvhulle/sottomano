use crate::group_indicators::indicator_group_content::IndicatorListing;
mod account_indicator;
mod compositor_indicator;
mod desktop_services_indicator;
mod kernel_indicator;
mod login_indicator;
mod seat_indicator;
mod service_manager_indicator;

use iced::{Subscription, Task};
use sottomano_surfaces::{
    background_runtime::{
        background_work::{first_delivery, own_bus_snapshot_subscription, snapshot_subscription},
        clock::Clock,
    },
    glyph_icons::phosphor::{Phosphor, Weight},
    indicator_group_identity::IndicatorGroupFamily,
};
use sottomano_system_readings::{
    SnapshotDelivery,
    host_machine_identity::hostname1_os_identity::OperatingSystemIdentity,
    login_session_presence::logind_session_facts::{SessionIdentity, SessionInfo},
    system_protocol_clients::dbus_desktop_buses::DesktopBuses,
    systemd_units_journal::{
        graphical_session_target::{GraphicalSession, GraphicalSessionTarget},
        user_service_manager::UserServiceManager,
    },
};
use sottomano_toml_config::Config;

use crate::{
    group_indicators::{
        group_indicator::GroupIndicator, indicator_group_content::IndicatorGroupContent,
        subscribed_snapshot::SubscribedSnapshot,
    },
    panel_menus::menu_routing::PanelMenusMessage,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoginSessionSource {
    OperatingSystem,
    SessionIdentity,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoginSessionBusRequest {
    Refresh(LoginSessionSource),
}

#[derive(Debug, Clone, Copy)]
pub enum LoginSessionInteraction {
    OnBuses(LoginSessionBusRequest),
}

#[derive(Default)]
pub struct LoginSessionGroup {
    system: SubscribedSnapshot<OperatingSystemIdentity>,
    identity: SubscribedSnapshot<SessionIdentity>,
    session: SubscribedSnapshot<SessionInfo>,
    service_manager: SubscribedSnapshot<UserServiceManager>,
    graphical: SubscribedSnapshot<GraphicalSession>,
    graphical_target: SubscribedSnapshot<GraphicalSessionTarget>,
}

#[derive(Debug)]
pub enum LoginSessionMessage {
    SystemFetched(SnapshotDelivery<OperatingSystemIdentity>),
    IdentityFetched(SnapshotDelivery<SessionIdentity>),
    SessionFetched(Box<SnapshotDelivery<SessionInfo>>),
    ServiceManagerFetched(SnapshotDelivery<UserServiceManager>),
    GraphicalFetched(SnapshotDelivery<GraphicalSession>),
    GraphicalTargetFetched(SnapshotDelivery<GraphicalSessionTarget>),
}

pub(super) fn session_card_sources(_: &Config) -> Subscription<PanelMenusMessage> {
    own_bus_snapshot_subscription::<SessionInfo, ()>((), |buses, ()| buses)
        .map(|delivery| LoginSessionMessage::SessionFetched(Box::new(delivery)))
        .map(PanelMenusMessage::from)
}

pub(super) fn service_manager_card_sources(_: &Config) -> Subscription<PanelMenusMessage> {
    own_bus_snapshot_subscription::<UserServiceManager, ()>((), |buses, ()| buses)
        .map(LoginSessionMessage::ServiceManagerFetched)
        .map(PanelMenusMessage::from)
}

pub(super) fn desktop_services_card_sources(_: &Config) -> Subscription<PanelMenusMessage> {
    own_bus_snapshot_subscription::<GraphicalSessionTarget, ()>((), |buses, ()| buses)
        .map(LoginSessionMessage::GraphicalTargetFetched)
        .map(PanelMenusMessage::from)
}

pub(super) fn compositor_card_sources(_: &Config) -> Subscription<PanelMenusMessage> {
    snapshot_subscription::<GraphicalSession>(())
        .map(LoginSessionMessage::GraphicalFetched)
        .map(PanelMenusMessage::from)
}

impl LoginSessionGroup {
    pub fn subscription(buses: &DesktopBuses) -> Subscription<LoginSessionMessage> {
        Subscription::batch([
            snapshot_subscription::<OperatingSystemIdentity>(buses.clone())
                .map(LoginSessionMessage::SystemFetched),
            snapshot_subscription::<SessionIdentity>(buses.clone())
                .map(LoginSessionMessage::IdentityFetched),
        ])
    }

    pub fn on_buses(
        &mut self,
        request: LoginSessionBusRequest,
        buses: &DesktopBuses,
    ) -> Task<LoginSessionMessage> {
        match request {
            LoginSessionBusRequest::Refresh(LoginSessionSource::OperatingSystem) => {
                first_delivery::<OperatingSystemIdentity>(buses.clone())
                    .map(LoginSessionMessage::SystemFetched)
            }
            LoginSessionBusRequest::Refresh(LoginSessionSource::SessionIdentity) => {
                first_delivery::<SessionIdentity>(buses.clone())
                    .map(LoginSessionMessage::IdentityFetched)
            }
        }
    }

    pub fn update(
        &mut self,
        message: LoginSessionMessage,
        clock: Clock,
    ) -> Task<LoginSessionMessage> {
        match message {
            LoginSessionMessage::SystemFetched(delivery) => {
                self.system.receive(delivery, clock);
            }
            LoginSessionMessage::IdentityFetched(delivery) => {
                self.identity.receive(delivery, clock);
            }
            LoginSessionMessage::SessionFetched(delivery) => {
                self.session.receive(*delivery, clock);
            }
            LoginSessionMessage::ServiceManagerFetched(delivery) => {
                self.service_manager.receive(delivery, clock);
            }
            LoginSessionMessage::GraphicalFetched(delivery) => {
                self.graphical.receive(delivery, clock);
            }
            LoginSessionMessage::GraphicalTargetFetched(delivery) => {
                self.graphical_target.receive(delivery, clock);
            }
        }
        Task::none()
    }

    pub fn interact(&mut self, interaction: LoginSessionInteraction) -> Task<LoginSessionMessage> {
        match interaction {
            LoginSessionInteraction::OnBuses(_) => Task::none(),
        }
    }

    #[must_use]
    pub fn group_content(&self) -> IndicatorGroupContent<'_> {
        IndicatorGroupContent::expandable(
            IndicatorGroupFamily::LoginSession,
            GroupIndicator::glyph_only(
                IndicatorGroupFamily::LoginSession.title(),
                Phosphor::StackSimple(Weight::Regular).into(),
            ),
            move || {
                IndicatorListing::Listed(
                    self.kernel_rows()
                        .into_iter()
                        .chain(self.identity.get().into_iter().flat_map(|identity| {
                            [
                                self.seat_row(identity),
                                self.login_row(identity),
                                self.account_row(identity),
                                self.service_manager_row(),
                                self.compositor_row(identity),
                                self.desktop_services_row(),
                            ]
                        }))
                        .collect(),
                )
            },
        )
    }
}

pub(super) fn identity_refresh() -> LoginSessionInteraction {
    LoginSessionInteraction::OnBuses(LoginSessionBusRequest::Refresh(
        LoginSessionSource::SessionIdentity,
    ))
}
