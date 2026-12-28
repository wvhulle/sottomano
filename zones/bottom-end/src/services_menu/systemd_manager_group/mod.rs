use std::{
    borrow::Cow,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::popovers::{MenuItem, MenuRowLayout};
use iced::{Element, Subscription};
use sottomano_panel_nodes::group_indicators::node_tree::{
    BusLink, CardOffer, ChildNodes, DrawPlacement, GroupHeadline, GroupState, HeadlineValue,
    IndicatorNode, KeyedChildEvent, Liveness, NodeAction, NodeGestures, NodeStateMessage,
    panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::{
        background_work::source_subscription, clock::Clock, terminal_command::TerminalCommand,
    },
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        IndicatorKey, hover_card_body::shown_hover_card::AlertWatch,
        latest_source_value::LatestSourceValue,
    },
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupKey, NodeName},
    indicator_keys::systemd_indicators::SystemdIndicatorKey,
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

mod boot_indicators;
mod boot_timeline;
mod failed_unit_toasts;
mod failed_units;
mod last_shutdown;
mod slow_jobs;

fn unit_toast_key(indicator: SystemdIndicatorKey, unit_name: String) -> OngoingKey {
    OngoingKey::SampleDetail {
        indicator: IndicatorKey {
            group: IndicatorGroupKey::sole(IndicatorGroupFamily::SystemdManager),
            name: Cow::Borrowed(indicator.title()),
        },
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
    pub indicators: ChildNodes<SystemdManagerGroup>,
    pub state: GroupState,
}

impl Default for SystemdManagerGroup {
    fn default() -> Self {
        let state = GroupState::from(IndicatorGroupKey::sole(
            IndicatorGroupFamily::SystemdManager,
        ));
        let indicators = ChildNodes::default()
            .quiet(
                &state,
                SystemdIndicatorKey::BootDuration,
                BootDuration::default(),
            )
            .quiet(
                &state,
                SystemdIndicatorKey::StartupUnits,
                StartupUnits::default(),
            )
            .toasting(
                &state,
                SystemdIndicatorKey::SlowSystemJobs,
                AlertWatch::Unwatched,
                SlowJobsIndicator::from(SystemdUnitScope::SystemWide),
            )
            .toasting(
                &state,
                SystemdIndicatorKey::SlowUserJobs,
                AlertWatch::Unwatched,
                SlowJobsIndicator::from(SystemdUnitScope::UserSession),
            )
            .toasting(
                &state,
                SystemdIndicatorKey::FailedSystemUnits,
                AlertWatch::Watched,
                FailedUnitsIndicator::from(SystemdUnitScope::SystemWide),
            )
            .toasting(
                &state,
                SystemdIndicatorKey::FailedUserUnits,
                AlertWatch::Watched,
                FailedUnitsIndicator::from(SystemdUnitScope::UserSession),
            )
            .quiet(
                &state,
                SystemdIndicatorKey::LastShutdown,
                LastShutdownIndicator::default(),
            );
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
        &self.indicators[key]
    }
}

impl PanelNode for SystemdManagerGroup {
    type ChildKey = SystemdIndicatorKey;
    type Child = dyn IndicatorNode<SystemdManagerGroup>;
    type ChildMessage = SystemdIndicatorMessage;
    type ChildInput<'parent> = SystemdInput<'parent>;
    type Message = SystemdManagerMessage;

    fn child_keys(&self) -> impl Iterator<Item = SystemdIndicatorKey> {
        self.indicators.entries.keys().copied()
    }
}

impl Display for SystemdManagerGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::SystemdManager.title())
    }
}

impl SystemdManagerGroup {
    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, SystemdManagerMessage>> {
        self.indicators.menu_rows(
            self.readings.input(&self.state),
            &self.state,
            config,
            clock,
            layout,
        )
    }

    #[must_use]
    pub fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
    ) -> Element<'node, SystemdManagerMessage> {
        self.indicators.group_view(
            GroupHeadline {
                title: self.to_string(),
                icon: status_glyph(
                    Phosphor::Speedometer(Weight::Regular).into(),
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
            },
            self.readings.input(&self.state),
            &self.state,
            config,
            clock,
            placement,
        )
    }

    #[must_use]
    pub fn card(&self, row: &NodeName, config: &Config, clock: Clock) -> CardOffer {
        self.indicators
            .named_card(row, self.readings.input(&self.state), config, clock)
    }

    pub fn update(
        &mut self,
        message: SystemdManagerMessage,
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
                    self.indicators.reading_changed(
                        key,
                        self.readings.input(&self.state),
                        &self.state,
                        config,
                        clock,
                    )
                })
                .collect()
            }
            SystemdManagerMessage::Indicator(KeyedChildEvent { key, event }) => {
                self.indicators.update(
                    key,
                    event,
                    self.readings.input(&self.state),
                    &self.state,
                    config,
                    clock,
                )
            }
            SystemdManagerMessage::State(message) => {
                self.readings.session_bus.adopt(&message);
                self.readings.system_bus.adopt(&message);
                self.indicators.state_changed(message, &mut self.state)
            }
        }
    }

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

    pub fn subscription(&self, config: &Config) -> Subscription<SystemdManagerMessage> {
        let boot_readers = [
            SystemdIndicatorKey::BootDuration,
            SystemdIndicatorKey::StartupUnits,
        ];
        let readers_liveness = self.indicators.liveness_among(boot_readers, &self.state);
        let boot = match self.state.liveness() {
            Liveness::Closed if readers_liveness == Liveness::Closed => Subscription::none(),
            Liveness::Closed | Liveness::Open | Liveness::Shown => self.boot_subscription(config),
        };
        Subscription::batch([
            boot,
            self.indicators
                .subscription(self.readings.input(&self.state), &self.state, config),
        ])
    }
}
