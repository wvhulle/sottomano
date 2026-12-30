use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::theming::text_color;
use iced::Subscription;
use sottomano_panel_nodes::group_indicators::node_tree::{
    BusLink, DrawPlacement, GroupHeadline, GroupNode, GroupState, HeadlineValue, IndicatorNode,
    KeyedChildEvent, KeyedGroupMessage, Liveness, NodeAction, NodeGestures, NodeStateMessage,
    Presence, group_state_changed, panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::latest_source_value::LatestSourceValue,
    indicator_group_key::IndicatorGroupFamily,
    indicator_keys::login_session_indicators::LoginSessionIndicatorKey,
    menu_handles::menu_group_keys::SessionGroupKey,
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
use crate::session_menu::{SessionInput, SessionMenu, menu_routing::SessionMenuMessage};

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
    pub indicators: BTreeMap<LoginSessionIndicatorKey, Box<dyn IndicatorNode<LoginSessionGroup>>>,
    pub state: GroupState,
}

impl Default for LoginSessionGroup {
    fn default() -> Self {
        let state = GroupState::default();
        let indicators = {
            let indicators: [(
                LoginSessionIndicatorKey,
                Box<dyn IndicatorNode<LoginSessionGroup>>,
            ); 7] = [
                (
                    LoginSessionIndicatorKey::Kernel,
                    Box::new(KernelIndicator::default()),
                ),
                (
                    LoginSessionIndicatorKey::Seat,
                    Box::new(SeatIndicator::default()),
                ),
                (
                    LoginSessionIndicatorKey::Login,
                    Box::new(LoginIndicator::default()),
                ),
                (
                    LoginSessionIndicatorKey::Account,
                    Box::new(AccountIndicator::default()),
                ),
                (
                    LoginSessionIndicatorKey::ServiceManager,
                    Box::new(ServiceManagerIndicator::default()),
                ),
                (
                    LoginSessionIndicatorKey::Compositor,
                    Box::new(CompositorIndicator::default()),
                ),
                (
                    LoginSessionIndicatorKey::DesktopServices,
                    Box::new(DesktopServicesIndicator::default()),
                ),
            ];
            BTreeMap::from(indicators)
        };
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
        self.indicators[&key].as_ref()
    }
}

impl PanelNode for LoginSessionGroup {
    type ChildKey = LoginSessionIndicatorKey;
    type Child = dyn IndicatorNode<LoginSessionGroup>;
    type ChildMessage = LoginSessionReading;
    type ChildInput<'parent> = LoginSessionInput<'parent>;
    type Message = LoginSessionMessage;

    fn child_keys(&self) -> impl Iterator<Item = LoginSessionIndicatorKey> {
        self.indicators.keys().copied()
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

impl GroupNode for LoginSessionGroup {
    type Parent = SessionMenu;

    fn group_state(&self) -> &GroupState {
        &self.state
    }

    fn child_input<'node>(&'node self, _input: SessionInput<'node>) -> LoginSessionInput<'node> {
        self.readings.input()
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::StackSimple(Weight::Regular).into()
    }

    fn headline<'node>(
        &'node self,
        _input: SessionInput<'node>,
        config: &'node Config,
        _clock: Clock,
        _placement: DrawPlacement,
    ) -> GroupHeadline<'node, Self::Message> {
        GroupHeadline {
            title: self.to_string(),
            icon: self
                .node_glyph()
                .view(config.theme.font.icon_size_px, text_color),
            value: HeadlineValue::Absent,
            gestures: NodeGestures::default(),
        }
    }

    fn update(
        &mut self,
        group_key: &SessionGroupKey,
        message: LoginSessionMessage,
        _input: SessionInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<LoginSessionMessage> {
        match message {
            LoginSessionMessage::Identity(delivery) => {
                self.readings.identity.receive(delivery, clock);
                NodeAction::None
            }
            LoginSessionMessage::Indicator(KeyedChildEvent { key, event }) => {
                Self::update_indicator(
                    &mut self.indicators,
                    KeyedChildEvent { key, event },
                    self.readings.input(),
                    group_key,
                    &self.state,
                    config,
                    clock,
                )
            }
            LoginSessionMessage::State(message) => {
                self.readings.system_bus.adopt(&message);
                self.readings.session_bus.adopt(&message);
                group_state_changed(&mut self.indicators, message, group_key, &mut self.state)
            }
        }
    }

    fn subscription(
        &self,
        _input: SessionInput<'_>,
        config: &Config,
    ) -> Subscription<LoginSessionMessage> {
        let identity_readers = [
            LoginSessionIndicatorKey::Seat,
            LoginSessionIndicatorKey::Login,
            LoginSessionIndicatorKey::Account,
            LoginSessionIndicatorKey::ServiceManager,
            LoginSessionIndicatorKey::Compositor,
            LoginSessionIndicatorKey::DesktopServices,
        ];
        let identity = match self.liveness_among(identity_readers, &self.state) {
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
            self.indicator_subscriptions(self.readings.input(), &self.state, config),
        ])
    }
}

impl From<KeyedGroupMessage<SessionGroupKey, LoginSessionMessage>> for SessionMenuMessage {
    fn from(keyed: KeyedGroupMessage<SessionGroupKey, LoginSessionMessage>) -> Self {
        SessionMenuMessage::LoginSession(keyed.message)
    }
}

impl TryFrom<SessionMenuMessage> for LoginSessionMessage {
    type Error = SessionMenuMessage;

    fn try_from(message: SessionMenuMessage) -> Result<Self, SessionMenuMessage> {
        match message {
            SessionMenuMessage::LoginSession(message) => Ok(message),
            other => Err(other),
        }
    }
}
