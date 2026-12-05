use std::borrow::Cow;

use iced::{Subscription, Task};
use sottomano_surfaces::{
    background_runtime::clock::Clock, indicator_group_identity::IndicatorGroupFamily,
};

use self::{
    failed_units_indicator::{
        FailedUnitsScope, failed_units_alert, failed_units_listing, failed_units_panel_visibility,
    },
    slow_jobs_indicator::{slow_jobs_alert, slow_jobs_listing, slow_jobs_panel_visibility},
};

mod boot_timeline_indicator;
mod failed_units_indicator;
mod last_shutdown_indicator;
mod slow_jobs_indicator;

use sottomano_surfaces::{
    background_runtime::{
        background_work::{copy_to_clipboard, logged_failure_task, snapshot_subscription},
        terminal_command::TerminalCommand,
    },
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::IndicatorKey,
    indicator_group_identity::IndicatorGroupIdentity,
    notification_toasts::ongoing_toast::OngoingKey,
    shell_theme::status_look::{Activity, StatusLook},
};
use sottomano_system_commands::systemd_units_journal::systemd_unit_restarts::restart_failed_unit;
use sottomano_system_readings::{
    SnapshotDelivery,
    system_protocol_clients::dbus_desktop_buses::{DesktopBuses, OnBus},
    systemd_units_journal::{
        SystemdUnitScope,
        boot_timeline::{BootTimeline, BootTimelineWatch, StartupSlowdownThresholds},
        failed_units::{FailedUnitRestart, FailedUnits},
        journal_previous_shutdown::LastShutdown,
        slow_running_jobs::{SlowJobs, SlowJobsWatch},
    },
};
use sottomano_toml_config::{
    Config, panel_menus::services_menu::systemd_manager::SystemdManagerConfig,
};

use crate::group_indicators::{
    group_indicator::{GroupIndicator, PanelVisibility},
    indicator_group_content::{
        IndicatorGroupContent, IndicatorGroupExpansion, IndicatorGroupExpansionMessage,
    },
    panel_node::NodeAlerts,
    subscribed_snapshot::SubscribedSnapshot,
};

fn unit_scope_icon(scope: SystemdUnitScope) -> Phosphor {
    match scope {
        SystemdUnitScope::UserSession => Phosphor::User(Weight::Regular),
        SystemdUnitScope::SystemWide => Phosphor::HardDrives(Weight::Regular),
    }
}

fn unit_toast_key(row_name: Cow<'static, str>, unit_name: String) -> OngoingKey {
    OngoingKey::SampleDetail {
        indicator: IndicatorKey {
            group: IndicatorGroupIdentity::sole(IndicatorGroupFamily::SystemdManager),
            name: row_name,
        },
        detail: Cow::Owned(unit_name),
    }
}

#[derive(Default)]
pub struct SystemdManagerGroup {
    boot: SubscribedSnapshot<BootTimeline>,
    failed_system: SubscribedSnapshot<FailedUnits>,
    failed_user: SubscribedSnapshot<FailedUnits>,
    slow_system_jobs: SubscribedSnapshot<SlowJobs>,
    slow_user_jobs: SubscribedSnapshot<SlowJobs>,
    last_shutdown: SubscribedSnapshot<LastShutdown>,
    expansion: IndicatorGroupExpansion,
}

#[derive(Debug)]
pub enum SystemdManagerMessage {
    Boot(SnapshotDelivery<BootTimeline>),
    FailedSystem(SnapshotDelivery<FailedUnits>),
    FailedUser(SnapshotDelivery<FailedUnits>),
    SlowSystemJobs(SnapshotDelivery<SlowJobs>),
    SlowUserJobs(SnapshotDelivery<SlowJobs>),
    LastShutdown(SnapshotDelivery<LastShutdown>),
}

#[derive(Debug, Clone)]
pub enum SystemdManagerInteraction {
    OpenLog(TerminalCommand),
    RestartFailedUnit(FailedUnitRestart),
    InspectCoredump(TerminalCommand),
    CopyToClipboard(String),
    Expansion(IndicatorGroupExpansionMessage),
}

impl SystemdManagerGroup {
    pub fn collapse(&mut self) {
        self.expansion.collapse();
    }

    pub fn subscription(
        config: &SystemdManagerConfig,
        buses: &DesktopBuses,
    ) -> Subscription<SystemdManagerMessage> {
        let systemd = |scope| OnBus {
            buses: buses.clone(),
            inputs: scope,
        };
        Subscription::batch([
            snapshot_subscription::<BootTimeline>(BootTimelineWatch {
                buses: buses.clone(),
                slow_unit: config.slow_boot_unit,
                slowdown_thresholds: StartupSlowdownThresholds {
                    warning_percent: config.slower_boot_warning_percent,
                    critical_percent: config.slower_boot_critical_percent,
                },
            })
            .map(SystemdManagerMessage::Boot),
            snapshot_subscription::<FailedUnits>(systemd(SystemdUnitScope::SystemWide))
                .map(SystemdManagerMessage::FailedSystem),
            snapshot_subscription::<FailedUnits>(systemd(SystemdUnitScope::UserSession))
                .map(SystemdManagerMessage::FailedUser),
            snapshot_subscription::<SlowJobs>(SlowJobsWatch {
                systemd: systemd(SystemdUnitScope::SystemWide),
                slow_after: config.slow_job,
            })
            .map(SystemdManagerMessage::SlowSystemJobs),
            snapshot_subscription::<SlowJobs>(SlowJobsWatch {
                systemd: systemd(SystemdUnitScope::UserSession),
                slow_after: config.slow_job,
            })
            .map(SystemdManagerMessage::SlowUserJobs),
            snapshot_subscription::<LastShutdown>(config.slow_shutdown_stop)
                .map(SystemdManagerMessage::LastShutdown),
        ])
    }

    pub fn update(
        &mut self,
        message: SystemdManagerMessage,
        clock: Clock,
    ) -> Task<SystemdManagerMessage> {
        match message {
            SystemdManagerMessage::Boot(delivery) => {
                self.boot.receive(delivery, clock);
            }
            SystemdManagerMessage::FailedSystem(delivery) => {
                self.failed_system.receive(delivery, clock);
            }
            SystemdManagerMessage::FailedUser(delivery) => {
                self.failed_user.receive(delivery, clock);
            }
            SystemdManagerMessage::SlowSystemJobs(delivery) => {
                self.slow_system_jobs.receive(delivery, clock);
            }
            SystemdManagerMessage::SlowUserJobs(delivery) => {
                self.slow_user_jobs.receive(delivery, clock);
            }
            SystemdManagerMessage::LastShutdown(delivery) => {
                self.last_shutdown.receive(delivery, clock);
            }
        }
        Task::none()
    }

    pub fn interact(
        &mut self,
        interaction: SystemdManagerInteraction,
    ) -> Task<SystemdManagerMessage> {
        match interaction {
            SystemdManagerInteraction::OpenLog(journal) => journal.open(),
            SystemdManagerInteraction::RestartFailedUnit(restart) => logged_failure_task(
                format!("systemd: restarting {}", restart.unit),
                restart_failed_unit(restart),
            ),
            SystemdManagerInteraction::InspectCoredump(command) => command.open(),
            SystemdManagerInteraction::CopyToClipboard(text) => copy_to_clipboard(text),
            SystemdManagerInteraction::Expansion(expansion_message) => {
                self.expansion.update(expansion_message);
                Task::none()
            }
        }
    }

    pub fn group_content<'view>(
        &'view self,
        config: &'view Config,
        clock: Clock,
    ) -> IndicatorGroupContent<'view> {
        let indicator_listing = move || {
            [
                self.boot_timeline_listing(config.calendar.locale),
                slow_jobs_listing(&self.slow_system_jobs, config, clock),
                slow_jobs_listing(&self.slow_user_jobs, config, clock),
                failed_units_listing(&self.failed_system, FailedUnitsScope::System, config, clock),
                failed_units_listing(&self.failed_user, FailedUnitsScope::User, config, clock),
                self.last_shutdown_listing(config),
            ]
            .into_iter()
            .collect()
        };
        IndicatorGroupContent::expandable(
            IndicatorGroupFamily::SystemdManager,
            GroupIndicator::glyph_only(
                IndicatorGroupFamily::SystemdManager.title(),
                Phosphor::Speedometer(Weight::Regular).into(),
            )
            .with_status_look(self.state()),
            &self.expansion,
            SystemdManagerInteraction::Expansion,
            indicator_listing,
        )
    }
}

impl SystemdManagerGroup {
    #[must_use]
    pub fn handle_alerts(&self, config: &Config, clock: Clock) -> NodeAlerts {
        let failed_alerts = [&self.failed_system, &self.failed_user]
            .into_iter()
            .filter_map(SubscribedSnapshot::get)
            .filter(|failed| failed_units_panel_visibility(failed) == PanelVisibility::Shown)
            .map(|failed| failed_units_alert(failed, config, clock));
        let slow_alerts = [&self.slow_system_jobs, &self.slow_user_jobs]
            .into_iter()
            .filter_map(SubscribedSnapshot::get)
            .filter(|jobs| slow_jobs_panel_visibility(jobs) == PanelVisibility::Shown)
            .map(|jobs| slow_jobs_alert(jobs, config, clock));
        failed_alerts
            .chain(slow_alerts)
            .map(|alert| {
                alert.node_alerts(
                    IndicatorGroupIdentity::sole(IndicatorGroupFamily::SystemdManager),
                    SystemdManagerInteraction::Expansion(IndicatorGroupExpansionMessage::Expand),
                    config.calendar.locale,
                    clock,
                )
            })
            .collect()
    }

    fn state(&self) -> StatusLook {
        match self.boot.get() {
            None => StatusLook {
                activity: Activity::Pending,
                ..StatusLook::default()
            },
            Some(_) => StatusLook::default(),
        }
    }
}
