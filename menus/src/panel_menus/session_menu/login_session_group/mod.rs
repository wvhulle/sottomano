use sottomano_surfaces::{
    indicator_group_identity::{IndicatorGroupIdentity, NodeName},
    shell_theme::status_look::StatusLook,
};
use sottomano_system_readings::SnapshotSource;

use self::{
    account::AccountIndicator,
    compositor::{CompositorIndicator, graphical_session_sections},
    desktop_services::{DesktopServicesIndicator, graphical_session_target_sections},
    kernel::KernelIndicator,
    login::{LoginIndicator, session_info_sections},
    seat::SeatIndicator,
    service_manager::{ServiceManagerIndicator, user_service_manager_sections},
};
use crate::group_indicators::{
    carded_row::CardedRow,
    glyph_headline::GlyphHeadline,
    indicator_drawing::NodeIcon,
    panel_node::{ErasedIndicator, ErasedNode, IndicatorGroup, PanelNode, SharedSource},
};
mod account;
mod compositor;
mod desktop_services;
mod kernel;
mod login;
mod seat;
mod service_manager;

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
    group_indicators::subscribed_snapshot::SubscribedSnapshot,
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

pub(super) fn session_card_sources() -> Subscription<PanelMenusMessage> {
    own_bus_snapshot_subscription::<SessionInfo, ()>((), |buses, ()| buses)
        .map(|delivery| LoginSessionMessage::SessionFetched(Box::new(delivery)))
        .map(PanelMenusMessage::from)
}

pub(super) fn service_manager_card_sources() -> Subscription<PanelMenusMessage> {
    own_bus_snapshot_subscription::<UserServiceManager, ()>((), |buses, ()| buses)
        .map(LoginSessionMessage::ServiceManagerFetched)
        .map(PanelMenusMessage::from)
}

pub(super) fn desktop_services_card_sources() -> Subscription<PanelMenusMessage> {
    own_bus_snapshot_subscription::<GraphicalSessionTarget, ()>((), |buses, ()| buses)
        .map(LoginSessionMessage::GraphicalTargetFetched)
        .map(PanelMenusMessage::from)
}

pub(super) fn compositor_card_sources() -> Subscription<PanelMenusMessage> {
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
}

impl<'model> PanelNode<'model> for &'model LoginSessionGroup {
    type Message = LoginSessionMessage;
    type Interaction = LoginSessionInteraction;
    type Child = ErasedNode<'model>;

    fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::LoginSession.title())
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::StackSimple(Weight::Regular).into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<ErasedNode<'model>> {
        let login = *self;
        let kernel = login.system.get().map(|system| {
            ErasedIndicator(CardedRow {
                row: KernelIndicator { system },
                describe: move || {
                    login
                        .system
                        .hover_card_with(KernelIndicator { system }.hover_card())
                        .into_iter()
                        .map(ErasedNode::from)
                        .collect()
                },
            })
            .into()
        });
        let identity_rows = login
            .identity
            .get()
            .into_iter()
            .flat_map(move |identity| login.identity_nodes(identity));
        kernel.into_iter().chain(identity_rows).collect()
    }
}

impl<'model> IndicatorGroup<'model> for &'model LoginSessionGroup {
    type Headline = ErasedIndicator<GlyphHeadline>;

    fn identity(&self) -> IndicatorGroupIdentity {
        IndicatorGroupIdentity::sole(IndicatorGroupFamily::LoginSession)
    }

    fn headline(&self) -> ErasedIndicator<GlyphHeadline> {
        ErasedIndicator(GlyphHeadline {
            name: NodeName::fixed(IndicatorGroupFamily::LoginSession.title()),
            status: StatusLook::default(),
        })
    }
}

impl LoginSessionGroup {
    fn identity_nodes<'model>(
        &'model self,
        identity: &'model SessionIdentity,
    ) -> Vec<ErasedNode<'model>> {
        self.session_identity_nodes(identity)
            .into_iter()
            .chain(self.desktop_session_nodes(identity))
            .collect()
    }

    fn session_identity_nodes<'model>(
        &'model self,
        identity: &'model SessionIdentity,
    ) -> [ErasedNode<'model>; 3] {
        let login = self;

        let seat = move || SeatIndicator {
            seat: &identity.seat,
            virtual_terminal: identity.virtual_terminal,
        };
        [
            ErasedIndicator(CardedRow {
                row: seat(),
                describe: move || {
                    login
                        .identity
                        .hover_card_with(seat().hover_card())
                        .into_iter()
                        .map(ErasedNode::from)
                        .collect()
                },
            })
            .into(),
            ErasedIndicator(CardedRow {
                row: LoginIndicator { identity },
                describe: move || {
                    login
                        .identity
                        .hover_card_with(LoginIndicator { identity }.hover_card())
                        .into_iter()
                        .chain(login.session.sections_described_by(session_info_sections))
                        .map(ErasedNode::from)
                        .chain([SharedSource::listed(
                            SessionInfo::NAME,
                            session_card_sources,
                        )])
                        .collect()
                },
            })
            .into(),
            ErasedIndicator(CardedRow {
                row: AccountIndicator { identity },
                describe: move || {
                    login
                        .identity
                        .hover_card_with(AccountIndicator { identity }.hover_card())
                        .into_iter()
                        .map(ErasedNode::from)
                        .collect()
                },
            })
            .into(),
        ]
    }

    fn desktop_session_nodes<'model>(
        &'model self,
        identity: &'model SessionIdentity,
    ) -> [ErasedNode<'model>; 3] {
        let login = self;
        [
            ErasedIndicator(CardedRow {
                row: ServiceManagerIndicator,
                describe: move || {
                    login
                        .identity
                        .hover_card_with(ServiceManagerIndicator::hover_card())
                        .into_iter()
                        .chain(
                            login
                                .service_manager
                                .sections_described_by(user_service_manager_sections),
                        )
                        .map(ErasedNode::from)
                        .chain([SharedSource::listed(
                            UserServiceManager::NAME,
                            service_manager_card_sources,
                        )])
                        .collect()
                },
            })
            .into(),
            ErasedIndicator(CardedRow {
                row: CompositorIndicator { identity },
                describe: move || {
                    login
                        .identity
                        .hover_card_with(CompositorIndicator { identity }.hover_card())
                        .into_iter()
                        .chain(
                            login
                                .graphical
                                .sections_described_by(graphical_session_sections),
                        )
                        .map(ErasedNode::from)
                        .chain([SharedSource::listed(
                            GraphicalSession::NAME,
                            compositor_card_sources,
                        )])
                        .collect()
                },
            })
            .into(),
            ErasedIndicator(CardedRow {
                row: DesktopServicesIndicator,
                describe: move || {
                    login
                        .identity
                        .hover_card_with(DesktopServicesIndicator::hover_card())
                        .into_iter()
                        .chain(
                            login
                                .graphical_target
                                .sections_described_by(graphical_session_target_sections),
                        )
                        .map(ErasedNode::from)
                        .chain([SharedSource::listed(
                            GraphicalSessionTarget::NAME,
                            desktop_services_card_sources,
                        )])
                        .collect()
                },
            })
            .into(),
        ]
    }
}
