use std::{
    borrow::Cow,
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use iced::Subscription;
use sottomano_panel_nodes::group_indicators::node_tree::{
    BusLink, DrawPlacement, GroupHeadline, GroupNode, GroupState, HeadlineValue, IndicatorNode,
    KeyedChildEvent, KeyedGroupMessage, Liveness, NodeAction, NodeGestures, NodeStateMessage,
    group_state_changed, panel_node::PanelNode, toasting_indicator,
};
use sottomano_surfaces::{
    background_runtime::{
        background_work::source_subscription, clock::Clock, terminal_command::TerminalCommand,
    },
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::shown_hover_card::AlertWatch, latest_source_value::LatestSourceValue,
    },
    indicator_group_key::IndicatorGroupFamily,
    indicator_keys::systemd_indicators::SystemdIndicatorKey,
    menu_handles::menu_group_keys::ServicesGroupKey,
    node_paths::{IndicatorPath, services_paths::ServicesIndicatorPath},
    notification_toasts::ongoing_toast::OngoingKey,
    shell_theme::{
        engaged_looks::status_glyph,
        status_look::{Activity, StatusLook},
    },
};
use sottomano_system_readings::{
    Source,
    system_protocol_clients::dbus_desktop_buses::{ScopeBus, SessionBus, SystemBus},
    systemd_units_journal::{
        SystemdUnitScope,
        boot_timeline::{BootTimeline, BootTimelineSource},
        failed_units::{FailedUnitRestart, FailedUnits, FailedUnitsSource},
        journal_previous_shutdown::{LastShutdown, LastShutdownSource},
        slow_running_jobs::{SlowJobs, SlowJobsSource},
    },
};
use sottomano_toml_config::Config;

use self::{
    boot_indicators::{BootDuration, StartupUnits},
    failed_units::FailedUnitsIndicator,
    last_shutdown::LastShutdownIndicator,
    slow_jobs::SlowJobsIndicator,
};
use crate::services_menu::{ServicesMenu, menu_routing::ServicesMenuMessage};

mod boot_indicators;
mod boot_timeline;
mod failed_unit_toasts;
mod failed_units;
mod last_shutdown;
mod slow_jobs;

fn unit_toast_key(indicator: SystemdIndicatorKey, unit_name: String) -> OngoingKey {
    OngoingKey::SampleDetail {
        indicator: IndicatorPath::from(ServicesIndicatorPath::SystemdManager(indicator)),
        detail: Cow::Owned(unit_name),
    }
}

#[derive(Debug, Clone)]
pub enum SystemdIndicatorMessage {
    Failed(Result<FailedUnits, <FailedUnitsSource as Source>::SourceError>),
    SlowJobs(Result<SlowJobs, <SlowJobsSource as Source>::SourceError>),
    Shutdown(Result<LastShutdown, <LastShutdownSource as Source>::SourceError>),
    OpenJournal,
    OpenLog(TerminalCommand),
    InspectCoredump(TerminalCommand),
    RestartFailedUnit(FailedUnitRestart),
    CopyToClipboard(String),
}

#[derive(Debug, Clone)]
pub enum SystemdManagerMessage {
    Boot(Result<BootTimeline, <BootTimelineSource as Source>::SourceError>),
    Indicator(KeyedChildEvent<SystemdIndicatorKey, SystemdIndicatorMessage>),
    State(NodeStateMessage),
}

#[derive(Clone, Copy)]
pub struct SystemdInput<'parent> {
    pub boot: &'parent LatestSourceValue<BootTimelineSource>,
    pub session_bus: &'parent BusLink<SessionBus>,
    pub system_bus: &'parent BusLink<SystemBus>,
    pub group_state: &'parent GroupState,
}

impl SystemdInput<'_> {
    fn scope_bus(&self, scope: SystemdUnitScope) -> BusLink<ScopeBus> {
        BusLink::serving_scope(scope, self.session_bus, self.system_bus)
    }
}

pub struct SystemdReadings {
    pub boot: LatestSourceValue<BootTimelineSource>,
    pub session_bus: BusLink<SessionBus>,
    pub system_bus: BusLink<SystemBus>,
}

impl SystemdReadings {
    const fn input<'group>(&'group self, group_state: &'group GroupState) -> SystemdInput<'group> {
        SystemdInput {
            boot: &self.boot,
            session_bus: &self.session_bus,
            system_bus: &self.system_bus,
            group_state,
        }
    }
}

pub struct SystemdManagerGroup {
    pub readings: SystemdReadings,
    pub indicators: BTreeMap<SystemdIndicatorKey, Box<dyn IndicatorNode<SystemdManagerGroup>>>,
    pub state: GroupState,
}

impl Default for SystemdManagerGroup {
    fn default() -> Self {
        let state = GroupState::default();
        let indicators = {
            let indicators: [(
                SystemdIndicatorKey,
                Box<dyn IndicatorNode<SystemdManagerGroup>>,
            ); 7] = [
                (
                    SystemdIndicatorKey::BootDuration,
                    Box::new(BootDuration::default()),
                ),
                (
                    SystemdIndicatorKey::StartupUnits,
                    Box::new(StartupUnits::default()),
                ),
                (
                    SystemdIndicatorKey::SlowSystemJobs,
                    toasting_indicator(
                        AlertWatch::Unwatched,
                        SlowJobsIndicator::from(SystemdUnitScope::SystemWide),
                    ),
                ),
                (
                    SystemdIndicatorKey::SlowUserJobs,
                    toasting_indicator(
                        AlertWatch::Unwatched,
                        SlowJobsIndicator::from(SystemdUnitScope::UserSession),
                    ),
                ),
                (
                    SystemdIndicatorKey::FailedSystemUnits,
                    toasting_indicator(
                        AlertWatch::Watched,
                        FailedUnitsIndicator::from(SystemdUnitScope::SystemWide),
                    ),
                ),
                (
                    SystemdIndicatorKey::FailedUserUnits,
                    toasting_indicator(
                        AlertWatch::Watched,
                        FailedUnitsIndicator::from(SystemdUnitScope::UserSession),
                    ),
                ),
                (
                    SystemdIndicatorKey::LastShutdown,
                    Box::new(LastShutdownIndicator::default()),
                ),
            ];
            BTreeMap::from(indicators)
        };
        Self {
            readings: SystemdReadings {
                boot: LatestSourceValue::default(),
                session_bus: BusLink::Connecting,
                system_bus: BusLink::Connecting,
            },
            indicators,
            state,
        }
    }
}

impl From<KeyedChildEvent<SystemdIndicatorKey, SystemdIndicatorMessage>> for SystemdManagerMessage {
    fn from(event: KeyedChildEvent<SystemdIndicatorKey, SystemdIndicatorMessage>) -> Self {
        SystemdManagerMessage::Indicator(event)
    }
}

impl From<NodeStateMessage> for SystemdManagerMessage {
    fn from(message: NodeStateMessage) -> Self {
        SystemdManagerMessage::State(message)
    }
}

impl Index<SystemdIndicatorKey> for SystemdManagerGroup {
    type Output = dyn IndicatorNode<SystemdManagerGroup>;

    fn index(&self, key: SystemdIndicatorKey) -> &Self::Output {
        self.indicators[&key].as_ref()
    }
}

impl PanelNode for SystemdManagerGroup {
    type ChildKey = SystemdIndicatorKey;
    type Child = dyn IndicatorNode<SystemdManagerGroup>;
    type ChildMessage = SystemdIndicatorMessage;
    type ChildInput<'parent> = SystemdInput<'parent>;
    type Message = SystemdManagerMessage;

    fn child_keys(&self) -> impl Iterator<Item = SystemdIndicatorKey> {
        self.indicators.keys().copied()
    }
}

impl Display for SystemdManagerGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::SystemdManager.title())
    }
}

impl SystemdManagerGroup {
    fn boot_subscription(&self, config: &Config) -> Subscription<SystemdManagerMessage> {
        let systemd_config = &config.panel_menus.services.systemd;
        self.readings
            .session_bus
            .subscription(|session_bus| {
                self.readings.system_bus.subscription(|system_bus| {
                    source_subscription(BootTimelineSource {
                        session_bus,
                        system_bus,
                        slow_unit: systemd_config.slow_unit_after,
                        slower_boot: systemd_config.slower_boot,
                    })
                })
            })
            .map(SystemdManagerMessage::Boot)
    }
}

impl GroupNode for SystemdManagerGroup {
    type Parent = ServicesMenu;

    fn group_state(&self) -> &GroupState {
        &self.state
    }

    fn child_input(&self, (): ()) -> SystemdInput<'_> {
        self.readings.input(&self.state)
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::Speedometer(Weight::Regular).into()
    }

    fn headline<'node>(
        &'node self,
        _input: (),
        config: &'node Config,
        _clock: Clock,
        _placement: DrawPlacement,
    ) -> GroupHeadline<'node, Self::Message> {
        GroupHeadline {
            title: self.to_string(),
            icon: status_glyph(
                self.node_glyph(),
                match self.readings.boot.get() {
                    Some(_) => StatusLook::default(),
                    None => StatusLook {
                        activity: Activity::Pending,
                        ..StatusLook::default()
                    },
                },
                config.theme.font.icon_size_px,
            ),
            value: HeadlineValue::Absent,
            gestures: NodeGestures::default(),
        }
    }

    fn update(
        &mut self,
        group_key: &ServicesGroupKey,
        message: SystemdManagerMessage,
        _input: (),
        config: &Config,
        clock: Clock,
    ) -> NodeAction<SystemdManagerMessage> {
        match message {
            SystemdManagerMessage::Boot(delivery) => {
                self.readings.boot.receive(delivery, clock);
                [
                    SystemdIndicatorKey::BootDuration,
                    SystemdIndicatorKey::StartupUnits,
                ]
                .into_iter()
                .map(|key| {
                    Self::readings_changed(
                        &mut self.indicators,
                        |changed_key| *changed_key == key,
                        self.readings.input(&self.state),
                        group_key,
                        config,
                        clock,
                    )
                })
                .collect()
            }
            SystemdManagerMessage::Indicator(KeyedChildEvent { key, event }) => {
                Self::update_indicator(
                    &mut self.indicators,
                    KeyedChildEvent { key, event },
                    self.readings.input(&self.state),
                    group_key,
                    &self.state,
                    config,
                    clock,
                )
            }
            SystemdManagerMessage::State(message) => {
                self.readings.session_bus.adopt(&message);
                self.readings.system_bus.adopt(&message);
                group_state_changed(&mut self.indicators, message, group_key, &mut self.state)
            }
        }
    }

    fn subscription(&self, _input: (), config: &Config) -> Subscription<SystemdManagerMessage> {
        let boot_readers = [
            SystemdIndicatorKey::BootDuration,
            SystemdIndicatorKey::StartupUnits,
        ];
        let readers_liveness = self.liveness_among(boot_readers, &self.state);
        let boot = match self.state.liveness() {
            Liveness::Closed if readers_liveness == Liveness::Closed => Subscription::none(),
            Liveness::Closed | Liveness::Open | Liveness::Shown => self.boot_subscription(config),
        };
        Subscription::batch([
            boot,
            self.indicator_subscriptions(self.readings.input(&self.state), &self.state, config),
        ])
    }
}

impl From<KeyedGroupMessage<ServicesGroupKey, SystemdManagerMessage>> for ServicesMenuMessage {
    fn from(keyed: KeyedGroupMessage<ServicesGroupKey, SystemdManagerMessage>) -> Self {
        ServicesMenuMessage::SystemdManager(keyed.message)
    }
}

impl TryFrom<ServicesMenuMessage> for SystemdManagerMessage {
    type Error = ServicesMenuMessage;

    fn try_from(message: ServicesMenuMessage) -> Result<Self, ServicesMenuMessage> {
        match message {
            ServicesMenuMessage::SystemdManager(message) => Ok(message),
            other => Err(other),
        }
    }
}
