use std::{
    collections::{BTreeMap, HashMap},
    path::{Path, PathBuf},
    pin::Pin,
    time::{Duration, SystemTime},
};

use futures::{FutureExt, Stream, StreamExt, stream::FusedStream};

use super::forgejo_runner_container_names::ForgejoTaskId;
use crate::{
    PushPolledSource, ReadCadence, Source,
    blocking_background_work::PreparedOnce,
    ci_runner_tasks::{
        CiRunnerTasks, CiTask, RunnerAccess, TaskDeadline, TaskRepository, TaskStopControl,
        TaskUsage, TaskWebLog, distinct_container_images,
        forgejo_runner_container_names::{ForgejoJobName, parse_forgejo_container_name},
        forgejo_runner_journal_repos::ForgejoTaskStart,
        sorted_unique,
    },
    podman_container_engine::{
        libpod_running_containers::{
            ENGINE_POLL_PERIOD, EngineContainers, RunningContainer,
            libpod_engine_sampler::EngineSampler,
        },
        running_set_changes::running_set_triggers,
    },
    source_loops::{SamplingNeed, push_poll_cadence, push_poll_loop},
    system_protocol_clients::journal_follow::{JournalFollowError, journal_windows},
};

#[derive(Debug, Clone, PartialEq, Eq)]
struct ForgejoTaskOrigin {
    repository: String,
    actions_page: TaskWebLog,
}

fn forgejo_tasks(
    engine: &EngineContainers,
    origins_by_task: &HashMap<ForgejoTaskId, ForgejoTaskOrigin>,
    engine_socket: &Path,
) -> Vec<CiTask> {
    let containers_by_task = engine.containers.iter().fold(
        BTreeMap::<ForgejoTaskId, Vec<&RunningContainer>>::new(),
        |mut containers_by_task, container| {
            if let Some(parsed) = parse_forgejo_container_name(&container.container_name) {
                containers_by_task
                    .entry(parsed.task_id)
                    .or_default()
                    .push(container);
            }
            containers_by_task
        },
    );
    containers_by_task
        .into_iter()
        .map(|(task_id, containers)| CiTask {
            repository: origins_by_task
                .get(&task_id)
                .map_or(TaskRepository::NotYetKnown, |origin| {
                    TaskRepository::Named(origin.repository.clone())
                }),
            web_log: origins_by_task
                .get(&task_id)
                .map_or(TaskWebLog::NotKnown, |origin| origin.actions_page.clone()),
            run_label: task_id.to_string(),
            started_at: containers
                .iter()
                .map(|container| container.started_at)
                .min()
                .unwrap_or(SystemTime::UNIX_EPOCH),
            deadline: TaskDeadline::NotExposed,
            activities: sorted_unique(containers.iter().filter_map(|container| {
                match parse_forgejo_container_name(&container.container_name)?.job_name {
                    ForgejoJobName::Named(job_name) => Some(job_name),
                    ForgejoJobName::NotInContainerName => None,
                }
            })),
            images: distinct_container_images(&containers),
            usage: TaskUsage::from(containers.as_slice()),
            stop_control: TaskStopControl::stopping_containers(engine_socket, &containers),
        })
        .collect()
}

#[derive(Debug, Clone, PartialEq)]
pub struct ForgejoRunnerTasks {
    pub runner: CiRunnerTasks,
}

pub struct ForgejoTaskWatch {
    sampler: EngineSampler,
    task_starts:
        Pin<Box<dyn Stream<Item = Result<Vec<ForgejoTaskStart>, JournalFollowError>> + Send>>,
    origins_by_task: HashMap<ForgejoTaskId, ForgejoTaskOrigin>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ForgejoRunnerTasksSource {
    pub unit_name: String,
    pub engine_socket: PathBuf,
}

impl Source for ForgejoRunnerTasksSource {
    type Value = ForgejoRunnerTasks;
    type SourceError = JournalFollowError;

    const NAME: &'static str = "Forgejo runner tasks";

    fn read_values(
        self,
    ) -> impl Stream<Item = Result<Self::Value, Self::SourceError>> + Send + 'static {
        push_poll_loop(self)
    }

    fn read_cadence(value: &Self::Value) -> ReadCadence {
        push_poll_cadence::<Self>(value)
    }
}

impl PushPolledSource for ForgejoRunnerTasksSource {
    type PollState = PreparedOnce<ForgejoTaskWatch>;

    fn change_triggers(
        &self,
    ) -> impl FusedStream<Item = Result<(), Self::SourceError>> + Send + 'static + use<> {
        running_set_triggers().fuse()
    }

    async fn poll(
        &self,
        task_watch: &mut PreparedOnce<ForgejoTaskWatch>,
    ) -> Result<ForgejoRunnerTasks, Self::SourceError> {
        let task_watch = task_watch.prepared_with(|| ForgejoTaskWatch {
            sampler: EngineSampler::new(self.engine_socket.clone()),
            task_starts: Box::pin(journal_windows::<ForgejoTaskStart>(())),
            origins_by_task: HashMap::new(),
        });
        while let Some(Some(started_window)) = task_watch.task_starts.next().now_or_never() {
            match started_window {
                Ok(task_starts) => task_watch.origins_by_task.extend(
                    task_starts
                        .into_iter()
                        .filter(|task_start| task_start.unit_name == self.unit_name)
                        .map(|task_start| {
                            (
                                task_start.task_id,
                                ForgejoTaskOrigin {
                                    repository: task_start.repository,
                                    actions_page: task_start.actions_page,
                                },
                            )
                        }),
                ),
                Err(journal_failure) => {
                    tracing::warn!(error = %journal_failure, "forgejo runner: journal read failed");
                }
            }
        }
        let runner = match task_watch.sampler.sample().await {
            Ok(engine) => CiRunnerTasks {
                tasks: forgejo_tasks(&engine, &task_watch.origins_by_task, &self.engine_socket),
                access: RunnerAccess::Complete,
            },
            Err(engine_failure) => CiRunnerTasks {
                tasks: Vec::new(),
                access: RunnerAccess::EngineUnreadable(engine_failure),
            },
        };
        Ok(ForgejoRunnerTasks { runner })
    }

    fn poll_period(_value: &Self::Value) -> Duration {
        ENGINE_POLL_PERIOD
    }

    fn sampling_need(value: &Self::Value) -> SamplingNeed {
        value.runner.sampling_need()
    }
}
