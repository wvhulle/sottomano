use chrono::Locale;
use sottomano_toml_config::severity::Severity;

use crate::group_indicators::indicator_group_content::IndicatorListing;
mod ci_runner_watches;
mod ci_task_indicator;
pub mod discovered_systemd_services;
mod runner_failure_indicator;

use std::borrow::Cow;

pub use ci_runner_watches::{CiRunnerSnapshot, CiRunnerWatches};
pub use ci_task_indicator::CiRunnerKind;
use ci_task_indicator::WatchedCiRunner;
use iced::{Subscription, Task};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::hover_card_body::Section,
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, IndicatorGroupTitle},
    shell_theme::indicator_state::{Activity, IndicatorState},
};
use sottomano_system_commands::{
    ci_runner_tasks::libpod_container_stop::stop_task_containers,
    sink_write_errors::GuestPowerError,
};
use sottomano_system_readings::{
    SnapshotDelivery,
    ci_runner_tasks::{
        TaskStopControl, forgejo_runner_tasks::ForgejoRunnerTasks,
        woodpecker_agent_tasks::WoodpeckerAgentTasks,
    },
    system_protocol_clients::dbus_desktop_buses::DesktopBuses,
};

use self::runner_failure_indicator::CiRunnerFailureIndicator;
use crate::{
    group_indicators::{
        group_indicator::GroupIndicator,
        indicator_group_content::{
            IndicatorGroupContent, IndicatorGroupExpansion, IndicatorGroupExpansionMessage,
        },
    },
    panel_menus::services_menu::ci_runs_group::discovered_systemd_services::{
        DiscoveredSystemdServices, ScopedServiceCommands,
    },
};

const CANCEL_RUN_HINT: &str = "Cancel run";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CiRunnerReference {
    kind: CiRunnerKind,
    runner_label: Cow<'static, str>,
}

impl From<&WatchedCiRunner<'_>> for CiRunnerReference {
    fn from(watched: &WatchedCiRunner<'_>) -> Self {
        Self {
            kind: watched.kind,
            runner_label: Cow::Owned(watched.runner_label.to_owned()),
        }
    }
}

#[derive(Default)]
pub struct CiRunsGroup {
    services: DiscoveredSystemdServices,
    woodpecker_watches: CiRunnerWatches<WoodpeckerAgentTasks>,
    forgejo_watches: CiRunnerWatches<ForgejoRunnerTasks>,
    expansion: IndicatorGroupExpansion,
}

#[derive(Debug)]
pub enum CiRunsMessage {
    Services(ScopedServiceCommands),
    WoodpeckerRunner(String, SnapshotDelivery<WoodpeckerAgentTasks>),
    ForgejoRunner(String, SnapshotDelivery<ForgejoRunnerTasks>),
    CancelAccepted(String),
    CancelRefused(String, GuestPowerError),
}

#[derive(Debug, Clone)]
pub enum CiRunsInteraction {
    Expansion(IndicatorGroupExpansionMessage),
    CancelRun(String, TaskStopControl),
}

fn cancel_run_task(run_label: String, stop_control: TaskStopControl) -> Task<CiRunsMessage> {
    match stop_control {
        TaskStopControl::NoContainerNow => Task::none(),
        TaskStopControl::StopContainers {
            engine_socket,
            container_ids,
        } => Task::perform(
            async move { stop_task_containers(&engine_socket, &container_ids).await },
            move |stopped| match stopped {
                Ok(()) => CiRunsMessage::CancelAccepted(run_label),
                Err(failure) => CiRunsMessage::CancelRefused(run_label, failure),
            },
        ),
    }
}

fn runner_hover_card<S: CiRunnerSnapshot>(
    watches: &CiRunnerWatches<S>,
    runner_label: &str,
    describe: impl FnOnce(WatchedCiRunner<'_>) -> Option<Vec<Section>>,
) -> Vec<Section> {
    let Some(snapshot) = watches.runners.get(runner_label) else {
        return Vec::new();
    };
    let Some(held_snapshot) = snapshot.get() else {
        return Vec::new();
    };
    let Some(body) = describe(WatchedCiRunner {
        kind: S::KIND,
        runner_label,
        runner: held_snapshot.runner(),
    }) else {
        return Vec::new();
    };
    snapshot.hover_card_with(body)
}

fn delivered_watched_runners<S: CiRunnerSnapshot>(
    watches: &CiRunnerWatches<S>,
) -> impl Iterator<Item = WatchedCiRunner<'_>> {
    watches
        .delivered_runners()
        .map(|(runner_label, runner)| WatchedCiRunner {
            kind: S::KIND,
            runner_label,
            runner,
        })
}

impl CiRunsGroup {
    pub fn collapse(&mut self) {
        self.expansion.collapse();
    }

    pub fn subscription(&self, buses: &DesktopBuses) -> Subscription<CiRunsMessage> {
        Subscription::batch([
            DiscoveredSystemdServices::subscription(buses).map(CiRunsMessage::Services),
            self.woodpecker_watches
                .subscription()
                .map(|(runner_label, delivery)| {
                    CiRunsMessage::WoodpeckerRunner(runner_label, delivery)
                }),
            self.forgejo_watches
                .subscription()
                .map(|(runner_label, delivery)| {
                    CiRunsMessage::ForgejoRunner(runner_label, delivery)
                }),
        ])
    }

    pub fn update(&mut self, message: CiRunsMessage, clock: Clock) -> Task<CiRunsMessage> {
        match message {
            CiRunsMessage::Services(scoped_commands) => {
                self.services.receive(scoped_commands, clock);
                self.woodpecker_watches.adopt_discovered(&self.services);
                self.forgejo_watches.adopt_discovered(&self.services);
            }
            CiRunsMessage::WoodpeckerRunner(runner_label, delivery) => {
                self.woodpecker_watches
                    .receive(runner_label, delivery, clock);
            }
            CiRunsMessage::ForgejoRunner(runner_label, delivery) => {
                self.forgejo_watches.receive(runner_label, delivery, clock);
            }
            CiRunsMessage::CancelAccepted(run_label) => {
                tracing::info!("stopped the containers of CI run {run_label}");
            }
            CiRunsMessage::CancelRefused(run_label, failure) => {
                tracing::warn!("cancelling CI run {run_label}: {failure}");
            }
        }
        Task::none()
    }

    pub fn interact(&mut self, interaction: CiRunsInteraction) -> Task<CiRunsMessage> {
        match interaction {
            CiRunsInteraction::Expansion(expansion_message) => {
                self.expansion.update(expansion_message);
                Task::none()
            }
            CiRunsInteraction::CancelRun(run_label, stop_control) => {
                cancel_run_task(run_label, stop_control)
            }
        }
    }

    fn watched_runners(&self) -> Vec<WatchedCiRunner<'_>> {
        delivered_watched_runners(&self.woodpecker_watches)
            .chain(delivered_watched_runners(&self.forgejo_watches))
            .collect()
    }

    fn runner_hover_card(
        &self,
        reference: &CiRunnerReference,
        describe: impl FnOnce(WatchedCiRunner<'_>) -> Option<Vec<Section>>,
    ) -> Vec<Section> {
        match reference.kind {
            CiRunnerKind::Woodpecker => {
                runner_hover_card(&self.woodpecker_watches, &reference.runner_label, describe)
            }
            CiRunnerKind::Forgejo => {
                runner_hover_card(&self.forgejo_watches, &reference.runner_label, describe)
            }
        }
    }

    pub fn group_content(&self, clock: Clock, locale: Locale) -> IndicatorGroupContent<'_> {
        let watched_runners = self.watched_runners();
        let total_runs = watched_runners
            .iter()
            .map(|watched| watched.runner.tasks.len())
            .sum();
        let mut rows = Vec::new();
        for watched in watched_runners {
            let reference = CiRunnerReference::from(&watched);
            if let Some(failure_indicator) = CiRunnerFailureIndicator::failing_runner(watched) {
                rows.push(self.runner_failure_row(failure_indicator, reference.clone()));
            }
            rows.extend(watched.runner.tasks.iter().map(|task| {
                self.ci_task_row(watched.kind, task, reference.clone(), clock, locale)
            }));
        }
        IndicatorGroupContent::expandable_instance(
            IndicatorGroupIdentity::sole(IndicatorGroupFamily::CiRuns),
            IndicatorGroupTitle::Named(ci_runs_title(total_runs).into()),
            GroupIndicator::glyph_only(
                IndicatorGroupTitle::Named(ci_runs_title(total_runs).into()).to_string(),
                Phosphor::FlowArrow(Weight::Regular).into(),
                IndicatorState {
                    activity: Activity::On,
                    severity: Severity::Normal,
                },
            ),
            &self.expansion,
            CiRunsInteraction::Expansion,
            IndicatorListing::Listed(rows),
        )
    }
}

fn ci_runs_title(total_runs: usize) -> String {
    match total_runs {
        1 => "1 CI run".to_owned(),
        _ => format!("{total_runs} CI runs"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_title_counts_the_active_runs() {
        assert_eq!(ci_runs_title(0), "0 CI runs");
        assert_eq!(ci_runs_title(1), "1 CI run");
        assert_eq!(ci_runs_title(3), "3 CI runs");
    }
}
