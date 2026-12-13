use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

use futures::Stream;

use crate::{
    BackoffSource, PushPolledSource, Source,
    blocking_background_work::PreparedOnce,
    ci_runner_tasks::{
        CiRunnerTasks, CiTask, RunnerAccess, TaskDeadline, TaskRepository, TaskStopControl,
        TaskUsage, TaskWebLog, distinct_container_images, sorted_unique,
        woodpecker_agent_varz::{AgentVarz, RunningWorkflow, fetch_agent_varz},
    },
    podman_container_engine::{
        libpod_running_containers::{
            ContainerCiIdentity, ENGINE_POLL_PERIOD, EngineContainers, EngineReadError,
            RunningContainer, libpod_engine_sampler::EngineSampler,
        },
        running_set_changes::running_set_triggers,
    },
    source_loops::SamplingNeed,
    system_protocol_clients::{
        http_json_client::{self, HttpJsonClient},
        journal_follow::JournalFollowError,
    },
};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct PipelineKey {
    repository: String,
    pipeline_number: String,
}

fn containers_of_pipeline<'engine>(
    engine: &'engine EngineContainers,
    key: &PipelineKey,
) -> Vec<&'engine RunningContainer> {
    engine
        .containers
        .iter()
        .filter(|container| match &container.ci_identity {
            ContainerCiIdentity::WoodpeckerStep(identity) => {
                identity.repository == key.repository
                    && identity.pipeline_number == key.pipeline_number
            }
            ContainerCiIdentity::NotWoodpecker => false,
        })
        .collect()
}

fn pipeline_web_log(containers: &[&RunningContainer]) -> TaskWebLog {
    containers
        .iter()
        .fold(TaskWebLog::NotKnown, |found_log, container| {
            match (found_log, &container.ci_identity) {
                (TaskWebLog::NotKnown, ContainerCiIdentity::WoodpeckerStep(identity)) => {
                    identity.pipeline_web_log.clone()
                }
                (found_log, _) => found_log,
            }
        })
}

fn woodpecker_tasks(
    varz: &AgentVarz,
    engine: &EngineContainers,
    engine_socket: &Path,
) -> Vec<CiTask> {
    let workflows_by_pipeline = varz.running.values().fold(
        BTreeMap::<PipelineKey, Vec<&RunningWorkflow>>::new(),
        |mut workflows_by_pipeline, workflow| {
            workflows_by_pipeline
                .entry(PipelineKey {
                    repository: workflow.repository.clone(),
                    pipeline_number: workflow.pipeline_number.clone(),
                })
                .or_default()
                .push(workflow);
            workflows_by_pipeline
        },
    );
    workflows_by_pipeline
        .into_iter()
        .map(|(key, workflows)| {
            let started_at = workflows
                .iter()
                .map(|workflow| workflow.started_at())
                .min()
                .unwrap_or_else(SystemTime::now);
            let deadline = workflows.iter().map(|workflow| workflow.deadline()).fold(
                TaskDeadline::NotExposed,
                |earliest, workflow_deadline| match earliest {
                    TaskDeadline::NotExposed => TaskDeadline::At(workflow_deadline),
                    TaskDeadline::At(earliest_at) => {
                        TaskDeadline::At(earliest_at.min(workflow_deadline))
                    }
                },
            );
            let containers = containers_of_pipeline(engine, &key);
            CiTask {
                run_label: format!("#{}", key.pipeline_number),
                repository: TaskRepository::Named(key.repository),
                started_at,
                deadline,
                activities: sorted_unique(
                    containers
                        .iter()
                        .map(|container| container.shown_name.clone()),
                ),
                images: distinct_container_images(&containers),
                usage: TaskUsage::from(containers.as_slice()),
                web_log: pipeline_web_log(&containers),
                stop_control: TaskStopControl::stopping_containers(engine_socket, &containers),
            }
        })
        .collect()
}

#[derive(Debug, Clone, PartialEq)]
pub struct WoodpeckerAgentTasks {
    pub runner: CiRunnerTasks,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct WoodpeckerAgentWatch {
    pub varz_url: String,
    pub engine_socket: PathBuf,
}

fn joined_agent_tasks(
    varz: &AgentVarz,
    engine_read: Result<EngineContainers, EngineReadError>,
    engine_socket: &Path,
) -> CiRunnerTasks {
    match engine_read {
        Ok(engine) => CiRunnerTasks {
            tasks: woodpecker_tasks(varz, &engine, engine_socket),
            access: RunnerAccess::Complete,
        },
        Err(failure) => CiRunnerTasks {
            tasks: woodpecker_tasks(
                varz,
                &EngineContainers {
                    containers: Vec::new(),
                },
                engine_socket,
            ),
            access: RunnerAccess::EngineUnreadable(failure),
        },
    }
}

fn unreachable_agent(failure: http_json_client::Error) -> CiRunnerTasks {
    CiRunnerTasks {
        tasks: Vec::new(),
        access: RunnerAccess::AgentUnreachable(failure),
    }
}

impl Source for WoodpeckerAgentTasks {
    type SourceError = JournalFollowError;
    type SourceInputs = WoodpeckerAgentWatch;

    const NAME: &'static str = "Woodpecker agent tasks";
}

#[derive(Default)]
pub struct AgentSampler {
    engine: PreparedOnce<EngineSampler>,
    http_client: HttpJsonClient,
}

impl PushPolledSource for WoodpeckerAgentTasks {
    type PollState = AgentSampler;

    fn change_triggers(
        _watch: &Self::SourceInputs,
    ) -> impl Stream<Item = Result<(), Self::SourceError>> + Send + 'static + use<> {
        running_set_triggers()
    }

    async fn poll(
        watch: &Self::SourceInputs,
        agent_sampler: &mut AgentSampler,
    ) -> Result<Self, Self::SourceError> {
        let engine_read = agent_sampler
            .engine
            .prepared_with(|| EngineSampler::new(watch.engine_socket.clone()))
            .sample()
            .await;
        let runner = fetch_agent_varz(&agent_sampler.http_client, &watch.varz_url)
            .await
            .map_or_else(unreachable_agent, |varz| {
                joined_agent_tasks(&varz, engine_read, &watch.engine_socket)
            });
        Ok(WoodpeckerAgentTasks { runner })
    }

    fn poll_period(&self) -> Duration {
        ENGINE_POLL_PERIOD
    }

    fn sampling_need(&self) -> SamplingNeed {
        self.runner.sampling_need()
    }
}

impl BackoffSource for WoodpeckerAgentTasks {
    const RETRY_DELAY: Duration = ENGINE_POLL_PERIOD;
}

#[cfg(test)]
mod tests {

    use chrono::DateTime;
    use serde_json::json;

    use super::*;

    const TEST_ENGINE_SOCKET: &str = "/run/agent/podman.sock";

    #[test]
    fn parallel_workflows_of_one_pipeline_share_one_task() {
        let varz: AgentVarz = serde_json::from_value(json!({
            "running": {
                "1": {
                    "repository": "wvhulle/sottomano",
                    "pipeline_number": "185",
                    "pipeline_started": "2026-11-05T17:43:26Z",
                    "pipeline_timeout": 1_000_000_000_u64,
                },
                "2": {
                    "repository": "wvhulle/sottomano",
                    "pipeline_number": "185",
                    "pipeline_started": "2026-11-05T17:40:00Z",
                    "pipeline_timeout": 1_000_000_000_u64,
                },
            },
        }))
        .expect("varz decodes");
        let tasks = woodpecker_tasks(
            &varz,
            &EngineContainers {
                containers: Vec::new(),
            },
            Path::new(TEST_ENGINE_SOCKET),
        );
        assert_eq!(tasks.len(), 1);
        assert_eq!(
            tasks[0].started_at,
            SystemTime::from(
                DateTime::parse_from_rfc3339("2026-11-05T17:40:00Z").expect("timestamp parses")
            )
        );
    }
}
