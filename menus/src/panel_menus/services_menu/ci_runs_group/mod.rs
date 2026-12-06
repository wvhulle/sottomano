use sottomano_surfaces::shell_theme::status_look::StatusLook;
use sottomano_toml_config::Config;

use crate::{
    group_indicators::{
        glyph_headline::GlyphHeadline,
        indicator_drawing::NodeIcon,
        panel_node::{ErasedIndicator, ErasedNode, IndicatorGroup, PanelNode},
    },
    panel_menus::services_menu::ci_runs_group::ci_task::CiTaskIndicator,
};

mod ci_runner_watches;
mod ci_task;
pub mod discovered_systemd_services;
mod runner_failure;

use std::borrow::Cow;

pub use ci_runner_watches::{CiRunnerSnapshot, CiRunnerWatches};
pub use ci_task::CiRunnerKind;
use ci_task::WatchedCiRunner;
use iced::{Subscription, Task};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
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

use self::runner_failure::CiRunnerFailureIndicator;
use crate::panel_menus::services_menu::ci_runs_group::discovered_systemd_services::{
    DiscoveredSystemdServices, ScopedServiceCommands,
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
}

fn ci_runs_title(total_runs: usize) -> String {
    match total_runs {
        1 => "1 CI run".to_owned(),
        _ => format!("{total_runs} CI runs"),
    }
}

impl<'model> PanelNode<'model> for &'model CiRunsGroup {
    type Message = CiRunsMessage;
    type Interaction = CiRunsInteraction;
    type Child = ErasedNode<'model>;

    fn name(&self) -> NodeName {
        let total_runs = self
            .watched_runners()
            .iter()
            .map(|watched| watched.runner.tasks.len())
            .sum();
        NodeName::Named(ci_runs_title(total_runs).into())
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::FlowArrow(Weight::Regular).into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<ErasedNode<'model>> {
        self.watched_runners()
            .into_iter()
            .flat_map(|watched| {
                let kind = watched.kind;
                let tasks = watched.runner.tasks.iter();
                let failure = CiRunnerFailureIndicator::failing_runner(watched)
                    .map(|failure_indicator| ErasedIndicator(failure_indicator).into());
                failure.into_iter().chain(
                    tasks.map(move |task| ErasedIndicator(CiTaskIndicator { kind, task }).into()),
                )
            })
            .collect()
    }
}

impl<'model> IndicatorGroup<'model> for &'model CiRunsGroup {
    type Headline = ErasedIndicator<GlyphHeadline>;

    fn identity(&self) -> IndicatorGroupIdentity {
        IndicatorGroupIdentity::sole(IndicatorGroupFamily::CiRuns)
    }

    fn headline(&self) -> ErasedIndicator<GlyphHeadline> {
        ErasedIndicator(GlyphHeadline {
            name: self.name(),
            status: StatusLook::default(),
        })
    }
}
