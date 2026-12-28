use std::{
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{
    popovers::{MenuItem, MenuRowLayout},
    theming::text_color,
};
use iced::{Element, Subscription};
use sottomano_panel_nodes::group_indicators::node_tree::{
    BusLink, CardOffer, ChildNodes, DrawPlacement, GroupHeadline, GroupState, HeadlineValue,
    IndicatorNode, KeyedChildEvent, Liveness, NodeAction, NodeGestures, NodeStateMessage, Presence,
    panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::latest_source_value::LatestSourceValue,
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupKey, NodeName},
    indicator_keys::login_session_indicators::LoginSessionIndicatorKey,
};
use sottomano_system_readings::{
    Source,
    host_machine_identity::hostname1_os_identity::{
        OperatingSystemIdentity, OperatingSystemIdentitySource,
    },
    login_session_presence::logind_session_facts::{
        SessionIdentity, SessionIdentitySource, SessionInfo, SessionInfoSource,
    },
    system_protocol_clients::dbus_desktop_buses::{SessionBus, SystemBus},
    systemd_units_journal::{
        graphical_session_target::{
            GraphicalSession, GraphicalSessionSource, GraphicalSessionTarget,
            GraphicalSessionTargetSource,
        },
        user_service_manager::{UserServiceManager, UserServiceManagerSource},
    },
};
use sottomano_toml_config::Config;

use self::{
    account::AccountIndicator, compositor::CompositorIndicator,
    desktop_services::DesktopServicesIndicator, kernel::KernelIndicator, login::LoginIndicator,
    seat::SeatIndicator, service_manager::ServiceManagerIndicator,
};

mod account;
mod compositor;
mod desktop_services;
mod kernel;
mod login;
mod seat;
mod service_manager;

#[derive(Debug, Clone)]
pub enum LoginSessionReading {
    System(Result<OperatingSystemIdentity, <OperatingSystemIdentitySource as Source>::SourceError>),
    Session(Box<Result<SessionInfo, <SessionInfoSource as Source>::SourceError>>),
    ServiceManager(Result<UserServiceManager, <UserServiceManagerSource as Source>::SourceError>),
    Graphical(Result<GraphicalSession, <GraphicalSessionSource as Source>::SourceError>),
    CompositorVersion(String),
    GraphicalTarget(
        Result<GraphicalSessionTarget, <GraphicalSessionTargetSource as Source>::SourceError>,
    ),
}

#[derive(Debug, Clone)]
pub enum LoginSessionMessage {
    Identity(Result<SessionIdentity, <SessionIdentitySource as Source>::SourceError>),
    Indicator(KeyedChildEvent<LoginSessionIndicatorKey, LoginSessionReading>),
    State(NodeStateMessage),
}

#[derive(Clone, Copy)]
pub struct LoginSessionInput<'parent> {
    pub identity: &'parent LatestSourceValue<SessionIdentitySource>,
    pub system_bus: &'parent BusLink<SystemBus>,
    pub session_bus: &'parent BusLink<SessionBus>,
}

pub struct LoginSessionReadings {
    pub identity: LatestSourceValue<SessionIdentitySource>,
    pub system_bus: BusLink<SystemBus>,
    pub session_bus: BusLink<SessionBus>,
}

pub struct LoginSessionGroup {
    pub readings: LoginSessionReadings,
    pub indicators: ChildNodes<LoginSessionGroup>,
    pub state: GroupState,
}

impl Default for LoginSessionGroup {
    fn default() -> Self {
        let state = GroupState::from(IndicatorGroupKey::sole(IndicatorGroupFamily::LoginSession));
        let indicators = ChildNodes::default()
            .quiet(
                &state,
                LoginSessionIndicatorKey::Kernel,
                KernelIndicator::default(),
            )
            .quiet(
                &state,
                LoginSessionIndicatorKey::Seat,
                SeatIndicator::default(),
            )
            .quiet(
                &state,
                LoginSessionIndicatorKey::Login,
                LoginIndicator::default(),
            )
            .quiet(
                &state,
                LoginSessionIndicatorKey::Account,
                AccountIndicator::default(),
            )
            .quiet(
                &state,
                LoginSessionIndicatorKey::ServiceManager,
                ServiceManagerIndicator::default(),
            )
            .quiet(
                &state,
                LoginSessionIndicatorKey::Compositor,
                CompositorIndicator::default(),
            )
            .quiet(
                &state,
                LoginSessionIndicatorKey::DesktopServices,
                DesktopServicesIndicator::default(),
            );
        Self {
            readings: LoginSessionReadings {
                identity: LatestSourceValue::default(),
                system_bus: BusLink::Connecting,
                session_bus: BusLink::Connecting,
            },
            indicators,
            state,
        }
    }
}

impl From<KeyedChildEvent<LoginSessionIndicatorKey, LoginSessionReading>> for LoginSessionMessage {
    fn from(event: KeyedChildEvent<LoginSessionIndicatorKey, LoginSessionReading>) -> Self {
        LoginSessionMessage::Indicator(event)
    }
}

impl From<NodeStateMessage> for LoginSessionMessage {
    fn from(message: NodeStateMessage) -> Self {
        LoginSessionMessage::State(message)
    }
}

impl Index<LoginSessionIndicatorKey> for LoginSessionGroup {
    type Output = dyn IndicatorNode<LoginSessionGroup>;

    fn index(&self, key: LoginSessionIndicatorKey) -> &Self::Output {
        &self.indicators[key]
    }
}

impl PanelNode for LoginSessionGroup {
    type ChildKey = LoginSessionIndicatorKey;
    type Child = dyn IndicatorNode<LoginSessionGroup>;
    type ChildMessage = LoginSessionReading;
    type ChildInput<'parent> = LoginSessionInput<'parent>;
    type Message = LoginSessionMessage;

    fn child_keys(&self) -> impl Iterator<Item = LoginSessionIndicatorKey> {
        self.indicators.entries.keys().copied()
    }
}

impl Display for LoginSessionGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::LoginSession.title())
    }
}

impl LoginSessionInput<'_> {
    fn identity_presence(&self) -> Presence {
        match self.identity.get() {
            Some(_) => Presence::Listed,
            None => Presence::Unlisted,
        }
    }
}

impl LoginSessionReadings {
    const fn input(&self) -> LoginSessionInput<'_> {
        LoginSessionInput {
            identity: &self.identity,
            system_bus: &self.system_bus,
            session_bus: &self.session_bus,
        }
    }
}

impl LoginSessionGroup {
    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, LoginSessionMessage>> {
        self.indicators
            .menu_rows(self.readings.input(), &self.state, config, clock, layout)
    }

    #[must_use]
    pub fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
    ) -> Element<'node, LoginSessionMessage> {
        self.indicators.group_view(
            GroupHeadline {
                title: self.to_string(),
                icon: IconGlyph::from(Phosphor::StackSimple(Weight::Regular))
                    .view(config.theme.font.icon_size_px, text_color),
                value: HeadlineValue::Absent,
                gestures: NodeGestures::default(),
            },
            self.readings.input(),
            &self.state,
            config,
            clock,
            placement,
        )
    }

    #[must_use]
    pub fn card(&self, row: &NodeName, config: &Config, clock: Clock) -> CardOffer {
        self.indicators
            .named_card(row, self.readings.input(), config, clock)
    }

    pub fn update(
        &mut self,
        message: LoginSessionMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<LoginSessionMessage> {
        match message {
            LoginSessionMessage::Identity(delivery) => {
                self.readings.identity.receive(delivery, clock);
                NodeAction::None
            }
            LoginSessionMessage::Indicator(KeyedChildEvent { key, event }) => {
                self.indicators.update(
                    key,
                    event,
                    self.readings.input(),
                    &self.state,
                    config,
                    clock,
                )
            }
            LoginSessionMessage::State(message) => {
                self.readings.system_bus.adopt(&message);
                self.readings.session_bus.adopt(&message);
                self.indicators.state_changed(message, &mut self.state)
            }
        }
    }

    pub fn subscription(&self, config: &Config) -> Subscription<LoginSessionMessage> {
        let identity_readers = [
            LoginSessionIndicatorKey::Seat,
            LoginSessionIndicatorKey::Login,
            LoginSessionIndicatorKey::Account,
            LoginSessionIndicatorKey::ServiceManager,
            LoginSessionIndicatorKey::Compositor,
            LoginSessionIndicatorKey::DesktopServices,
        ];
        let identity = match self
            .indicators
            .liveness_among(identity_readers, &self.state)
        {
            Liveness::Open | Liveness::Shown => self
                .readings
                .system_bus
                .subscription(|system_bus| {
                    source_subscription(SessionIdentitySource { system_bus })
                })
                .map(LoginSessionMessage::Identity),
            Liveness::Closed => Subscription::none(),
        };
        Subscription::batch([
            identity,
            self.indicators
                .subscription(self.readings.input(), &self.state, config),
        ])
    }
}
