use std::sync::Arc;

use corredo::engagement::Engagement;
use sottomano_panel_nodes::group_indicators::node_tree::{BusLink, CardedNode};
use sottomano_surfaces::background_runtime::background_work::pushed_subscription;
use sottomano_system_readings::system_protocol_clients::dbus_desktop_buses::{
    SessionBus, SystemBus,
};
mod boot_rows;
mod boot_timeline;
mod failed_unit_toasts;
mod failed_units;
mod group_rows_view;
mod last_shutdown;
mod slow_jobs;

use std::{borrow::Cow, time::Duration};

use corredo::popovers::{MenuRow, MenuRowContent, MenuRowEmphasis};
use iced::{
    Alignment, Element, Subscription,
    widget::{Row, row},
};
use sottomano_panel_nodes::group_indicators::node_tree::{
    AlertDeclaration, DrawPlacement, GroupState, IndicatorState, Liveness, NodeAction,
    NodeStateMessage, PanelItem, PanelNode, PinState,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        IndicatorKey, hover_card_body::shown_hover_card::AlertWatch,
        latest_source_value::LatestSourceValue,
    },
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    notification_toasts::ongoing_toast::OngoingKey,
    shell_theme::{
        engaged_looks::status_glyph,
        menu_row_metrics::menu_metrics,
        status_look::{Activity, StatusLook},
    },
};
use sottomano_system_readings::{
    Source,
    systemd_units_journal::{
        SystemdUnitScope,
        boot_timeline::{BootTimeline, BootTimelineWatch, StartupSlowdownThresholds},
        journal_previous_shutdown::LastShutdown,
    },
};
use sottomano_toml_config::Config;

use self::{
    boot_rows::{
        BootDuration, STARTUP_UNITS_NAME, StartupUnits, boot_duration_alert, startup_units_alert,
    },
    failed_units::{FailedUnitsMessage, FailedUnitsRow},
    last_shutdown::{LastShutdownMessage, LastShutdownRow},
    slow_jobs::{SlowJobsMessage, SlowJobsRow},
};

fn unit_toast_key(row_name: Cow<'static, str>, unit_name: String) -> OngoingKey {
    OngoingKey::SampleDetail {
        indicator: IndicatorKey {
            group: IndicatorGroupIdentity::sole(IndicatorGroupFamily::SystemdManager),
            name: row_name,
        },
        detail: Cow::Owned(unit_name),
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct BootWatchSettings {
    slow_unit: Duration,
    slowdown_thresholds: StartupSlowdownThresholds,
}

pub struct SystemdManagerGroup {
    pub boot: LatestSourceValue<BootTimeline>,
    pub boot_duration: BootDuration,
    pub startup_units: StartupUnits,
    pub slow_system_jobs: SlowJobsRow,
    pub slow_user_jobs: SlowJobsRow,
    pub failed_system: FailedUnitsRow,
    pub failed_user: FailedUnitsRow,
    pub last_shutdown: LastShutdownRow,
    pub state: GroupState,
    pub session_bus: BusLink<SessionBus>,
    pub system_bus: BusLink<SystemBus>,
}

#[derive(Debug, Clone)]
pub enum SystemdManagerMessage {
    Boot(Result<Arc<BootTimeline>, <BootTimeline as Source>::SourceError>),
    BootDuration(NodeStateMessage),
    StartupUnits(NodeStateMessage),
    SlowSystemJobs(SlowJobsMessage),
    SlowUserJobs(SlowJobsMessage),
    FailedSystem(FailedUnitsMessage),
    FailedUser(FailedUnitsMessage),
    LastShutdown(LastShutdownMessage),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for SystemdManagerMessage {
    fn from(message: NodeStateMessage) -> Self {
        SystemdManagerMessage::State(message)
    }
}

impl Default for SystemdManagerGroup {
    fn default() -> Self {
        let state = GroupState {
            alerting: AlertDeclaration::Declared,
            ..GroupState::from(IndicatorGroupIdentity::sole(
                IndicatorGroupFamily::SystemdManager,
            ))
        };
        let row_state = |name| IndicatorState::from(state.row_key(&NodeName::fixed(name)));
        let failed_units = |scope, name| FailedUnitsRow {
            scope_bus: BusLink::Connecting,
            scope,
            failed: LatestSourceValue::default(),
            state: IndicatorState {
                alerting: AlertDeclaration::Declared,
                default_watch: AlertWatch::Watched,
                ..row_state(name)
            },
        };
        let slow_jobs = |scope, name| SlowJobsRow {
            scope_bus: BusLink::Connecting,
            scope,
            jobs: LatestSourceValue::default(),
            state: IndicatorState {
                alerting: AlertDeclaration::Declared,
                ..row_state(name)
            },
        };
        Self {
            session_bus: BusLink::Connecting,
            system_bus: BusLink::Connecting,
            boot: LatestSourceValue::default(),
            boot_duration: BootDuration {
                state: IndicatorState {
                    alerting: AlertDeclaration::Declared,
                    ..row_state(BootTimeline::NAME)
                },
            },
            startup_units: StartupUnits {
                state: IndicatorState {
                    alerting: AlertDeclaration::Declared,
                    ..row_state(STARTUP_UNITS_NAME)
                },
            },
            slow_system_jobs: slow_jobs(SystemdUnitScope::SystemWide, "Slow system jobs"),
            slow_user_jobs: slow_jobs(SystemdUnitScope::UserSession, "Slow user jobs"),
            failed_system: failed_units(SystemdUnitScope::SystemWide, "Failed system units"),
            failed_user: failed_units(SystemdUnitScope::UserSession, "Failed user units"),
            last_shutdown: LastShutdownRow {
                shutdown: LatestSourceValue::default(),
                state: IndicatorState {
                    alerting: AlertDeclaration::Declared,
                    ..row_state(LastShutdown::NAME)
                },
            },
            state,
        }
    }
}

impl SystemdManagerGroup {
    fn icon_view<'node>(&self, config: &Config) -> Element<'node, SystemdManagerMessage> {
        let look = match self.boot.get() {
            Some(_) => StatusLook::default(),
            None => StatusLook {
                activity: Activity::Pending,
                ..StatusLook::default()
            },
        };
        status_glyph(
            Phosphor::Speedometer(Weight::Regular).into(),
            look,
            config.theme.font.icon_size_px,
        )
    }

    fn forward_to_rows(
        &mut self,
        message: &NodeStateMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<SystemdManagerMessage> {
        NodeAction::Batch(vec![
            self.boot_duration
                .update(message.clone(), config, clock, &self.state)
                .map(SystemdManagerMessage::BootDuration),
            self.startup_units
                .update(message.clone(), config, clock, &self.state)
                .map(SystemdManagerMessage::StartupUnits),
            self.slow_system_jobs
                .update(
                    SlowJobsMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(SystemdManagerMessage::SlowSystemJobs),
            self.slow_user_jobs
                .update(
                    SlowJobsMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(SystemdManagerMessage::SlowUserJobs),
            self.failed_system
                .update(
                    FailedUnitsMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(SystemdManagerMessage::FailedSystem),
            self.failed_user
                .update(
                    FailedUnitsMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(SystemdManagerMessage::FailedUser),
            self.last_shutdown
                .update(
                    LastShutdownMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(SystemdManagerMessage::LastShutdown),
        ])
    }
}

impl PanelNode for SystemdManagerGroup {
    type Message = SystemdManagerMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, SystemdManagerMessage> {
        match placement {
            DrawPlacement::MenuHeader(layout) | DrawPlacement::MenuRow(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| self.icon_view(config))
                    .value(Row::new())
                    .toggles(self.state.toggles(config, MenuRowEmphasis::Plain)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => Row::with_children(
                (self.state.pin == PinState::Pinned)
                    .then(|| {
                        PanelItem::new(self.view(
                            config,
                            clock,
                            DrawPlacement::Handle(Engagement::default()),
                            (),
                            (),
                        ))
                        .group_view(&self.state, config)
                    })
                    .into_iter()
                    .chain(self.placed_rows(
                        config,
                        clock,
                        DrawPlacement::PanelItem,
                        |_row_state, element| element,
                    )),
            )
            .align_y(Alignment::Center)
            .into(),
            DrawPlacement::Handle(_) => row![self.icon_view(config)]
                .align_y(Alignment::Center)
                .into(),
        }
    }

    fn update(
        &mut self,
        message: SystemdManagerMessage,
        config: &Config,
        clock: Clock,
        _parent_state: Self::ParentState<'_>,
    ) -> NodeAction<SystemdManagerMessage> {
        match message {
            SystemdManagerMessage::Boot(delivery) => {
                self.boot.receive_pushed(delivery);
                let Some(timeline) = self.boot.get() else {
                    return NodeAction::None;
                };
                NodeAction::Batch(vec![
                    self.boot_duration
                        .state
                        .raised(
                            &boot_duration_alert(timeline),
                            &self.boot_duration.name(),
                            config,
                            clock,
                            &self.state,
                        )
                        .map(SystemdManagerMessage::BootDuration),
                    self.startup_units
                        .state
                        .raised(
                            &startup_units_alert(timeline),
                            &self.startup_units.name(),
                            config,
                            clock,
                            &self.state,
                        )
                        .map(SystemdManagerMessage::StartupUnits),
                ])
            }
            SystemdManagerMessage::BootDuration(message) => self
                .boot_duration
                .update(message, config, clock, &self.state)
                .map(SystemdManagerMessage::BootDuration),
            SystemdManagerMessage::StartupUnits(message) => self
                .startup_units
                .update(message, config, clock, &self.state)
                .map(SystemdManagerMessage::StartupUnits),
            SystemdManagerMessage::SlowSystemJobs(message) => self
                .slow_system_jobs
                .update(message, config, clock, &self.state)
                .map(SystemdManagerMessage::SlowSystemJobs),
            SystemdManagerMessage::SlowUserJobs(message) => self
                .slow_user_jobs
                .update(message, config, clock, &self.state)
                .map(SystemdManagerMessage::SlowUserJobs),
            SystemdManagerMessage::FailedSystem(message) => self
                .failed_system
                .update(message, config, clock, &self.state)
                .map(SystemdManagerMessage::FailedSystem),
            SystemdManagerMessage::FailedUser(message) => self
                .failed_user
                .update(message, config, clock, &self.state)
                .map(SystemdManagerMessage::FailedUser),
            SystemdManagerMessage::LastShutdown(message) => self
                .last_shutdown
                .update(message, config, clock, &self.state)
                .map(SystemdManagerMessage::LastShutdown),
            SystemdManagerMessage::State(
                message
                @ (NodeStateMessage::Restore(_) | NodeStateMessage::BusConnectionChanged(_)),
            ) => {
                self.session_bus.adopt(&message);
                self.system_bus.adopt(&message);

                let restored = self.state.update(message.clone());
                NodeAction::Batch(vec![
                    restored,
                    self.forward_to_rows(&message, config, clock),
                ])
            }
            SystemdManagerMessage::State(message) => {
                self.session_bus.adopt(&message);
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
    ) -> Subscription<SystemdManagerMessage> {
        let readers_live = [
            self.state.liveness(),
            self.boot_duration.state.liveness(&self.state),
            self.startup_units.state.liveness(&self.state),
        ]
        .iter()
        .any(|liveness| *liveness != Liveness::Closed);
        let systemd_manager = &config.panel_menus.services.systemd_manager;
        let shared_readings = if readers_live {
            self.session_bus
                .subscription(|session_bus| {
                    self.system_bus.subscription(|system_bus| {
                        let subscription_key = BootWatchSettings {
                            slow_unit: systemd_manager.slow_boot_unit,
                            slowdown_thresholds: StartupSlowdownThresholds {
                                warning_percent: systemd_manager.slower_boot_warning_percent,
                                critical_percent: systemd_manager.slower_boot_critical_percent,
                            },
                        };
                        let settings = subscription_key.clone();
                        pushed_subscription::<BootTimeline>(BootTimelineWatch {
                            session_bus,
                            system_bus,
                            slow_unit: settings.slow_unit,
                            slowdown_thresholds: settings.slowdown_thresholds,
                        })
                        .with(subscription_key)
                    })
                })
                .map(|(_settings, delivery)| SystemdManagerMessage::Boot(delivery))
        } else {
            Subscription::none()
        };
        Subscription::batch([
            shared_readings,
            self.slow_system_jobs
                .subscription(config, &self.state)
                .map(SystemdManagerMessage::SlowSystemJobs),
            self.slow_user_jobs
                .subscription(config, &self.state)
                .map(SystemdManagerMessage::SlowUserJobs),
            self.failed_system
                .subscription(config, &self.state)
                .map(SystemdManagerMessage::FailedSystem),
            self.failed_user
                .subscription(config, &self.state)
                .map(SystemdManagerMessage::FailedUser),
            self.last_shutdown
                .subscription(config, &self.state)
                .map(SystemdManagerMessage::LastShutdown),
        ])
    }
}
