use std::collections::BTreeMap;

use iced::Subscription;
use sottomano_surfaces::{
    background_runtime::{
        background_work::{SourceDelivery, source_subscription},
        clock::Clock,
    },
    hover_cards::{
        hover_card_body::{Section, SectionBody},
        latest_source_value::LatestSourceValue,
    },
    indicator_keys::ci_run_indicators::CiRunnerKind,
};
use sottomano_system_readings::{
    Source,
    ci_runner_tasks::{
        CiRunnerTasks, forgejo_runner_tasks::ForgejoRunnerTasksSource,
        systemd_service_runner_discovery::DiscoveredCiRunner,
        woodpecker_agent_tasks::WoodpeckerAgentTasksSource,
    },
    system_protocol_clients::journal_follow::JournalFollowError,
    systemd_units_journal::{SystemdUnitScope, service_commands::ServiceCommand},
};

use crate::services_menu::discovered_systemd_services::DiscoveredSystemdServices;

#[derive(Clone, Copy)]
pub struct WatchedCiRunner<'snapshot> {
    pub kind: CiRunnerKind,
    pub runner_label: &'snapshot str,
    pub runner: &'snapshot CiRunnerTasks,
}

pub trait CiRunnerSnapshot: Source<SourceError = JournalFollowError> {
    const KIND: CiRunnerKind;

    fn runner(value: &Self::Value) -> &CiRunnerTasks;

    fn discovered(
        scope: SystemdUnitScope,
        command: &ServiceCommand,
    ) -> Option<DiscoveredCiRunner<Self>>;
}

impl CiRunnerSnapshot for WoodpeckerAgentTasksSource {
    const KIND: CiRunnerKind = CiRunnerKind::Woodpecker;

    fn runner(value: &Self::Value) -> &CiRunnerTasks {
        &value.runner
    }

    fn discovered(
        scope: SystemdUnitScope,
        command: &ServiceCommand,
    ) -> Option<DiscoveredCiRunner<Self>> {
        WoodpeckerAgentTasksSource::discovered(scope, command)
    }
}

impl CiRunnerSnapshot for ForgejoRunnerTasksSource {
    const KIND: CiRunnerKind = CiRunnerKind::Forgejo;

    fn runner(value: &Self::Value) -> &CiRunnerTasks {
        &value.runner
    }

    fn discovered(
        scope: SystemdUnitScope,
        command: &ServiceCommand,
    ) -> Option<DiscoveredCiRunner<Self>> {
        ForgejoRunnerTasksSource::discovered(scope, command)
    }
}

pub struct CiRunnerWatches<S: CiRunnerSnapshot> {
    discovered_runners: Vec<DiscoveredCiRunner<S>>,
    pub runners: BTreeMap<String, LatestSourceValue<S>>,
}

impl<S: CiRunnerSnapshot> Default for CiRunnerWatches<S> {
    fn default() -> Self {
        Self {
            discovered_runners: Vec::new(),
            runners: BTreeMap::new(),
        }
    }
}

impl<S: CiRunnerSnapshot> CiRunnerWatches<S> {
    pub fn subscription<Message: Send + 'static>(
        &self,
        delivered: fn(String, SourceDelivery<S>) -> Message,
    ) -> Subscription<Message> {
        Subscription::batch(self.discovered_runners.iter().map(|discovered| {
            source_subscription(discovered.source.clone())
                .with((discovered.label.clone(), delivered))
                .map(|((label, delivered), fetch)| delivered(label, fetch))
        }))
    }

    pub fn adopt_discovered(&mut self, services: &DiscoveredSystemdServices) {
        let discovered_runners: Vec<DiscoveredCiRunner<S>> =
            services.discovered(S::discovered).collect();
        self.runners.retain(|runner_label, _| {
            discovered_runners
                .iter()
                .any(|discovered| &discovered.label == runner_label)
        });
        self.discovered_runners = discovered_runners;
    }

    pub fn receive(&mut self, runner_label: String, delivery: SourceDelivery<S>, clock: Clock) {
        self.runners
            .entry(runner_label)
            .or_default()
            .receive(delivery, clock);
    }

    pub fn delivered_runners(&self) -> impl Iterator<Item = WatchedCiRunner<'_>> {
        self.discovered_runners.iter().filter_map(|discovered| {
            let latest = self.runners.get(&discovered.label)?;
            Some(WatchedCiRunner {
                kind: S::KIND,
                runner_label: discovered.label.as_str(),
                runner: S::runner(latest.get()?),
            })
        })
    }
}

#[derive(Default)]
pub struct CiRunnerReadings {
    pub woodpecker_watches: CiRunnerWatches<WoodpeckerAgentTasksSource>,
    pub forgejo_watches: CiRunnerWatches<ForgejoRunnerTasksSource>,
}

impl CiRunnerReadings {
    pub fn watched_runners(&self) -> impl Iterator<Item = WatchedCiRunner<'_>> {
        self.woodpecker_watches
            .delivered_runners()
            .chain(self.forgejo_watches.delivered_runners())
    }

    #[must_use]
    pub fn runner_section(
        &self,
        runner_kind: CiRunnerKind,
        runner_label: &str,
        title: &'static str,
        body: SectionBody,
    ) -> Section {
        match runner_kind {
            CiRunnerKind::Woodpecker => {
                self.woodpecker_watches.runners[runner_label].titled_section(title, |_tasks| body)
            }
            CiRunnerKind::Forgejo => {
                self.forgejo_watches.runners[runner_label].titled_section(title, |_tasks| body)
            }
        }
    }
}
