use std::path::PathBuf;

use crate::{
    ci_runner_tasks::{
        forgejo_runner_tasks::ForgejoRunnerTasksSource,
        woodpecker_agent_tasks::WoodpeckerAgentTasksSource,
    },
    podman_container_engine::systemd_service_engine_discovery::unix_socket_of_uri,
    systemd_units_journal::{
        ScopedSystemdUnit, SystemdUnitScope, service_commands::ServiceCommand,
    },
};

pub(crate) const WOODPECKER_AGENT_PROGRAM: &str = "woodpecker-agent";
pub(crate) const FORGEJO_RUNNER_PROGRAM: &str = "forgejo-runner";
const FORGEJO_DAEMON_SUBCOMMAND: [&str; 1] = ["daemon"];
const DOCKER_HOST_VARIABLE: &str = "DOCKER_HOST";
const DOCKER_DEFAULT_SOCKET: &str = "/var/run/docker.sock";
const HEALTHCHECK_ADDRESS_VARIABLE: &str = "WOODPECKER_HEALTHCHECK_ADDR";
const HEALTHCHECK_DEFAULT_ADDRESS: &str = ":3000";
const UNSPECIFIED_HOSTS: [&str; 3] = ["", "0.0.0.0", "[::]"];
const LOOPBACK_HOST: &str = "localhost";

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DiscoveredCiRunner<RunnerSource> {
    pub unit: ScopedSystemdUnit,
    pub label: String,
    pub source: RunnerSource,
}

fn runner_label(command: &ServiceCommand, program_name: &str) -> String {
    let unit_stem = command.unit_stem();
    unit_stem
        .strip_prefix(program_name)
        .and_then(|suffix| suffix.strip_prefix('-'))
        .filter(|instance_name| !instance_name.is_empty())
        .unwrap_or(unit_stem)
        .to_owned()
}

fn engine_socket(command: &ServiceCommand) -> Option<PathBuf> {
    command.variable(DOCKER_HOST_VARIABLE).map_or_else(
        || Some(PathBuf::from(DOCKER_DEFAULT_SOCKET)),
        unix_socket_of_uri,
    )
}

fn varz_url_of_healthcheck_address(listen_address: &str) -> Option<String> {
    let (host, port) = listen_address.rsplit_once(':')?;
    let reachable_host = if UNSPECIFIED_HOSTS.contains(&host) {
        LOOPBACK_HOST
    } else {
        host
    };
    Some(format!("http://{reachable_host}:{port}/varz"))
}

fn discovered_runner<RunnerSource>(
    scope: SystemdUnitScope,
    command: &ServiceCommand,
    program_name: &str,
    source: RunnerSource,
) -> DiscoveredCiRunner<RunnerSource> {
    DiscoveredCiRunner {
        unit: ScopedSystemdUnit {
            scope,
            unit_name: command.unit.clone(),
        },
        label: runner_label(command, program_name),
        source,
    }
}

impl WoodpeckerAgentTasksSource {
    #[must_use]
    pub fn discovered(
        scope: SystemdUnitScope,
        command: &ServiceCommand,
    ) -> Option<DiscoveredCiRunner<Self>> {
        if command.program_name() != Some(WOODPECKER_AGENT_PROGRAM) {
            return None;
        }
        let source = WoodpeckerAgentTasksSource {
            varz_url: varz_url_of_healthcheck_address(
                command
                    .variable(HEALTHCHECK_ADDRESS_VARIABLE)
                    .unwrap_or(HEALTHCHECK_DEFAULT_ADDRESS),
            )?,
            engine_socket: engine_socket(command)?,
        };
        Some(discovered_runner(
            scope,
            command,
            WOODPECKER_AGENT_PROGRAM,
            source,
        ))
    }
}

impl ForgejoRunnerTasksSource {
    #[must_use]
    pub fn discovered(
        scope: SystemdUnitScope,
        command: &ServiceCommand,
    ) -> Option<DiscoveredCiRunner<Self>> {
        let runs_daemon = (command.program_name() == Some(FORGEJO_RUNNER_PROGRAM))
            && command
                .arguments_after(&FORGEJO_DAEMON_SUBCOMMAND)
                .is_some();
        if !runs_daemon {
            return None;
        }
        let source = ForgejoRunnerTasksSource {
            unit_name: command.unit.clone(),
            engine_socket: engine_socket(command)?,
        };
        Some(discovered_runner(
            scope,
            command,
            FORGEJO_RUNNER_PROGRAM,
            source,
        ))
    }
}
