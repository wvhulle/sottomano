use std::collections::HashMap;

use procfs::process::Process;
use sottomano_ctl::system_ids::ProcessId;

use crate::{
    container_runtime_facts::ContainerInitProcess,
    system_protocol_clients::procfs_process_tree::ProcessTable,
};

const CONMON_COMMAND_NAME: &str = "conmon";
const CONTAINER_ID_FLAGS: [&str; 2] = ["-c", "--cid"];

#[derive(Debug, Default)]
pub(crate) struct ConmonSessions {
    conmon_pids_by_container_id: HashMap<String, Vec<ProcessId>>,
}

fn attached_container_id(arguments: &[String]) -> Option<&str> {
    arguments
        .windows(2)
        .find(|flag_and_value| CONTAINER_ID_FLAGS.contains(&flag_and_value[0].as_str()))
        .map(|flag_and_value| flag_and_value[1].as_str())
}

impl FromIterator<(ProcessId, Vec<String>)> for ConmonSessions {
    fn from_iter<CommandLines: IntoIterator<Item = (ProcessId, Vec<String>)>>(
        command_lines: CommandLines,
    ) -> Self {
        let conmon_pids_by_container_id = command_lines.into_iter().fold(
            HashMap::<String, Vec<ProcessId>>::new(),
            |mut conmon_pids_by_container_id, (conmon_pid, arguments)| {
                if let Some(container_id) = attached_container_id(&arguments) {
                    conmon_pids_by_container_id
                        .entry(container_id.to_owned())
                        .or_default()
                        .push(conmon_pid);
                }
                conmon_pids_by_container_id
            },
        );
        Self {
            conmon_pids_by_container_id,
        }
    }
}

impl ConmonSessions {
    pub(crate) fn read_current(table: &ProcessTable) -> Self {
        table
            .pids_named(CONMON_COMMAND_NAME)
            .iter()
            .filter_map(|&conmon_pid| {
                let arguments = Process::try_from(conmon_pid)
                    .and_then(|conmon_process| conmon_process.cmdline())
                    .inspect_err(|read_failure| {
                        tracing::debug!(
                            "podman: command line of conmon {conmon_pid} unreadable: \
                             {read_failure}"
                        );
                    })
                    .ok()?;
                Some((conmon_pid, arguments))
            })
            .collect()
    }

    pub(crate) fn measured_roots(
        &self,
        container_id: &str,
        init_process: ContainerInitProcess,
    ) -> Vec<ProcessId> {
        let conmon_pids = self
            .conmon_pids_by_container_id
            .get(container_id)
            .map_or_else(Vec::new, Clone::clone);
        match init_process {
            ContainerInitProcess::Running(init_pid) => {
                conmon_pids.into_iter().chain([init_pid]).collect()
            }
            ContainerInitProcess::Absent => conmon_pids,
        }
    }
}
