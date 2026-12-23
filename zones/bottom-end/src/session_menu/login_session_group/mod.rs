use std::sync::Arc;

use sottomano_panel_nodes::group_indicators::node_tree::BusLink;
use sottomano_surfaces::background_runtime::background_work::pushed_subscription;
use sottomano_system_readings::{
    Source, login_session_presence::logind_session_facts::SessionIdentitySource,
    system_protocol_clients::dbus_desktop_buses::SystemBus,
};
mod account;
pub mod compositor;
mod desktop_services;
pub mod kernel;
mod login;
mod login_card;
mod seat;
mod service_manager;

use corredo::{
    popovers::{MenuItem, MenuRow, MenuRowContent, MenuRowLayout},
    theming::text_color,
};
use iced::{Alignment, Element, Subscription, widget::Row};
use sottomano_panel_nodes::group_indicators::{
    node_tree::{
        DrawPlacement, GroupState, IndicatorState, Liveness, NodeAction, NodeStateMessage,
        PanelItem, PanelNode, PinState, Presence,
    },
    row_selection::RowSelection,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::latest_source_value::LatestSourceValue,
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    shell_theme::menu_row_metrics::menu_metrics,
};
use sottomano_system_readings::login_session_presence::logind_session_facts::SessionIdentity;
use sottomano_toml_config::Config;

use self::{
    account::{ACCOUNT_NAME, AccountRow},
    compositor::{COMPOSITOR_NAME, CompositorMessage, CompositorRow, CompositorVersion},
    desktop_services::{DESKTOP_SERVICES_NAME, DesktopServicesMessage, DesktopServicesRow},
    kernel::{KERNEL_NAME, KernelMessage, KernelRow},
    login::{LOGIN_NAME, LoginMessage, LoginRow},
    seat::{SEAT_NAME, SeatRow},
    service_manager::{SERVICE_MANAGER_NAME, ServiceManagerMessage, ServiceManagerRow},
};

pub struct LoginSessionGroup {
    pub identity: LatestSourceValue<SessionIdentitySource>,
    pub kernel: KernelRow,
    pub seat: SeatRow,
    pub login: LoginRow,
    pub account: AccountRow,
    pub service_manager: ServiceManagerRow,
    pub compositor: CompositorRow,
    pub desktop_services: DesktopServicesRow,
    pub state: GroupState,
    pub system_bus: BusLink<SystemBus>,
}

#[derive(Debug, Clone)]
pub enum LoginSessionMessage {
    Identity(Result<Arc<SessionIdentity>, <SessionIdentitySource as Source>::SourceError>),
    Kernel(KernelMessage),
    Seat(NodeStateMessage),
    Login(LoginMessage),
    Account(NodeStateMessage),
    ServiceManager(ServiceManagerMessage),
    Compositor(CompositorMessage),
    DesktopServices(DesktopServicesMessage),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for LoginSessionMessage {
    fn from(message: NodeStateMessage) -> Self {
        LoginSessionMessage::State(message)
    }
}

impl Default for LoginSessionGroup {
    fn default() -> Self {
        let state = GroupState::from(IndicatorGroupIdentity::sole(
            IndicatorGroupFamily::LoginSession,
        ));
        let row_state = |name| IndicatorState::from(state.row_key(&NodeName::fixed(name)));
        Self {
            system_bus: BusLink::Connecting,
            identity: LatestSourceValue::default(),
            kernel: KernelRow {
                system_bus: BusLink::Connecting,
                system: LatestSourceValue::default(),
                state: row_state(KERNEL_NAME),
            },
            seat: SeatRow {
                state: row_state(SEAT_NAME),
            },
            login: LoginRow {
                system_bus: BusLink::Connecting,
                session: LatestSourceValue::default(),
                state: row_state(LOGIN_NAME),
            },
            account: AccountRow {
                state: row_state(ACCOUNT_NAME),
            },
            service_manager: ServiceManagerRow {
                session_bus: BusLink::Connecting,
                service_manager: LatestSourceValue::default(),
                state: row_state(SERVICE_MANAGER_NAME),
            },
            compositor: CompositorRow {
                graphical: LatestSourceValue::default(),
                compositor_version: CompositorVersion::Unreported,
                state: row_state(COMPOSITOR_NAME),
            },
            desktop_services: DesktopServicesRow {
                session_bus: BusLink::Connecting,
                graphical_target: LatestSourceValue::default(),
                state: row_state(DESKTOP_SERVICES_NAME),
            },
            state,
        }
    }
}

impl LoginSessionGroup {
    #[must_use]
    pub fn identity_presence(&self) -> Presence {
        match self.identity.get() {
            Some(_) => Presence::Listed,
            None => Presence::Unlisted,
        }
    }

    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, LoginSessionMessage>> {
        self.placed_rows(
            config,
            clock,
            DrawPlacement::MenuRow(layout),
            RowSelection::Listed,
            |row_state: &IndicatorState, element| row_state.menu_item(element, &self.state),
        )
    }

    fn placed_rows<'node, Placed>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: DrawPlacement,
        selection: RowSelection,
        placed: impl Fn(&IndicatorState, Element<'node, LoginSessionMessage>) -> Placed,
    ) -> Vec<Placed> {
        let kernel_rows = match self.kernel.presence() {
            Presence::Listed if selection.admits(self.kernel.state.effective_pin(&self.state)) => {
                vec![placed(
                    &self.kernel.state,
                    self.kernel
                        .view(config, clock, place, (), &self.state)
                        .map(LoginSessionMessage::Kernel),
                )]
            }
            Presence::Listed | Presence::Unlisted => Vec::new(),
        };
        let identity_rows: Vec<Placed> = match self.identity_presence() {
            Presence::Listed => [
                selection
                    .admits(self.seat.state.effective_pin(&self.state))
                    .then(|| {
                        placed(
                            &self.seat.state,
                            self.seat
                                .view(config, clock, place, &self.identity, &self.state)
                                .map(LoginSessionMessage::Seat),
                        )
                    }),
                selection
                    .admits(self.login.state.effective_pin(&self.state))
                    .then(|| {
                        placed(
                            &self.login.state,
                            self.login
                                .view(config, clock, place, &self.identity, &self.state)
                                .map(LoginSessionMessage::Login),
                        )
                    }),
                selection
                    .admits(self.account.state.effective_pin(&self.state))
                    .then(|| {
                        placed(
                            &self.account.state,
                            self.account
                                .view(config, clock, place, &self.identity, &self.state)
                                .map(LoginSessionMessage::Account),
                        )
                    }),
                selection
                    .admits(self.service_manager.state.effective_pin(&self.state))
                    .then(|| {
                        placed(
                            &self.service_manager.state,
                            self.service_manager
                                .view(config, clock, place, &self.identity, &self.state)
                                .map(LoginSessionMessage::ServiceManager),
                        )
                    }),
                selection
                    .admits(self.compositor.state.effective_pin(&self.state))
                    .then(|| {
                        placed(
                            &self.compositor.state,
                            self.compositor
                                .view(config, clock, place, &self.identity, &self.state)
                                .map(LoginSessionMessage::Compositor),
                        )
                    }),
                selection
                    .admits(self.desktop_services.state.effective_pin(&self.state))
                    .then(|| {
                        placed(
                            &self.desktop_services.state,
                            self.desktop_services
                                .view(config, clock, place, &self.identity, &self.state)
                                .map(LoginSessionMessage::DesktopServices),
                        )
                    }),
            ]
            .into_iter()
            .flatten()
            .collect(),
            Presence::Unlisted => Vec::new(),
        };
        kernel_rows.into_iter().chain(identity_rows).collect()
    }

    fn forward_to_rows(
        &mut self,
        message: &NodeStateMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<LoginSessionMessage> {
        NodeAction::Batch(vec![
            self.kernel
                .update(
                    KernelMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(LoginSessionMessage::Kernel),
            self.seat
                .update(message.clone(), config, clock, &self.state)
                .map(LoginSessionMessage::Seat),
            self.login
                .update(
                    LoginMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(LoginSessionMessage::Login),
            self.account
                .update(message.clone(), config, clock, &self.state)
                .map(LoginSessionMessage::Account),
            self.service_manager
                .update(
                    ServiceManagerMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(LoginSessionMessage::ServiceManager),
            self.compositor
                .update(
                    CompositorMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(LoginSessionMessage::Compositor),
            self.desktop_services
                .update(
                    DesktopServicesMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(LoginSessionMessage::DesktopServices),
        ])
    }
}

impl PanelNode for LoginSessionGroup {
    type Message = LoginSessionMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, LoginSessionMessage> {
        fn icon_view<'node>(config: &Config) -> Element<'node, LoginSessionMessage> {
            IconGlyph::from(Phosphor::StackSimple(Weight::Regular))
                .view(config.theme.font.icon_size_px, text_color)
        }

        match placement {
            DrawPlacement::MenuHeader(layout) | DrawPlacement::MenuRow(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config))
                    .toggles(self.state.toggles(config)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => {
                let headline = (self.state.pin == PinState::Pinned)
                    .then(|| PanelItem::new(icon_view(config)).group_view(&self.state, config));
                Row::with_children(headline.into_iter().chain(self.placed_rows(
                    config,
                    clock,
                    placement,
                    RowSelection::Pinned,
                    |_row_state, element| element,
                )))
                .align_y(Alignment::Center)
                .into()
            }
            DrawPlacement::Handle(_) => icon_view(config),
        }
    }

    fn update(
        &mut self,
        message: LoginSessionMessage,
        config: &Config,
        clock: Clock,
        _parent_state: Self::ParentState<'_>,
    ) -> NodeAction<LoginSessionMessage> {
        match message {
            LoginSessionMessage::Identity(delivery) => {
                self.identity.receive_pushed(delivery);
                NodeAction::None
            }
            LoginSessionMessage::Kernel(message) => self
                .kernel
                .update(message, config, clock, &self.state)
                .map(LoginSessionMessage::Kernel),
            LoginSessionMessage::Seat(message) => self
                .seat
                .update(message, config, clock, &self.state)
                .map(LoginSessionMessage::Seat),
            LoginSessionMessage::Login(message) => self
                .login
                .update(message, config, clock, &self.state)
                .map(LoginSessionMessage::Login),
            LoginSessionMessage::Account(message) => self
                .account
                .update(message, config, clock, &self.state)
                .map(LoginSessionMessage::Account),
            LoginSessionMessage::ServiceManager(message) => self
                .service_manager
                .update(message, config, clock, &self.state)
                .map(LoginSessionMessage::ServiceManager),
            LoginSessionMessage::Compositor(message) => self
                .compositor
                .update(message, config, clock, &self.state)
                .map(LoginSessionMessage::Compositor),
            LoginSessionMessage::DesktopServices(message) => self
                .desktop_services
                .update(message, config, clock, &self.state)
                .map(LoginSessionMessage::DesktopServices),
            LoginSessionMessage::State(
                message
                @ (NodeStateMessage::Restore(_) | NodeStateMessage::BusConnectionChanged(_)),
            ) => {
                self.system_bus.adopt(&message);

                let restored = self.state.update(message.clone());
                NodeAction::Batch(vec![
                    restored,
                    self.forward_to_rows(&message, config, clock),
                ])
            }
            LoginSessionMessage::State(message) => {
                self.system_bus.adopt(&message);

                let changed = self.state.update(message);
                NodeAction::Batch(vec![
                    changed,
                    self.forward_to_rows(&NodeStateMessage::GroupChanged, config, clock),
                ])
            }
        }
    }

    fn subscription(
        &self,
        config: &Config,
        _parent_state: Self::ParentState<'_>,
    ) -> Subscription<LoginSessionMessage> {
        let readers_live = [
            self.seat.state.liveness(&self.state),
            self.login.state.liveness(&self.state),
            self.account.state.liveness(&self.state),
            self.service_manager.state.liveness(&self.state),
            self.compositor.state.liveness(&self.state),
            self.desktop_services.state.liveness(&self.state),
        ]
        .iter()
        .any(|liveness| *liveness != Liveness::Closed);
        let shared_readings = if readers_live {
            self.system_bus
                .subscription(|system_bus| {
                    pushed_subscription(SessionIdentitySource { system_bus })
                })
                .map(LoginSessionMessage::Identity)
        } else {
            Subscription::none()
        };
        Subscription::batch([
            shared_readings,
            self.kernel
                .subscription(config, &self.state)
                .map(LoginSessionMessage::Kernel),
            self.login
                .subscription(config, &self.state)
                .map(LoginSessionMessage::Login),
            self.service_manager
                .subscription(config, &self.state)
                .map(LoginSessionMessage::ServiceManager),
            self.compositor
                .subscription(config, &self.state)
                .map(LoginSessionMessage::Compositor),
            self.desktop_services
                .subscription(config, &self.state)
                .map(LoginSessionMessage::DesktopServices),
        ])
    }
}
