use std::{path::PathBuf, time::Instant};

use serde_json::json;
use sottomano_ctl::system_ids::{ProcessId, ProcessParent};
use uom::si::{f64::Ratio, ratio::percent};

use super::{libpod_engine_sampler::HostProcesses, libpod_listed_containers::ListedContainer, *};
use crate::{
    podman_container_engine::procfs_conmon_sessions::ConmonSessions,
    system_protocol_clients::procfs_process_tree::{ProcessSample, ProcessTable},
};

fn processes_without_conmon(samples: impl IntoIterator<Item = ProcessSample>) -> HostProcesses {
    HostProcesses {
        process_table: ProcessTable::from_iter(samples),
        conmon_sessions: ConmonSessions::default(),
        cgroup_memory_of: |_| None,
    }
}

fn listed_step_container() -> ListedContainer {
    serde_json::from_value(json!({
        "Id": "abc",
        "Names": ["wp_01M6"],
        "Image": "docker.io/nixos/nix:latest",
        "State": "running",
        "Pid": 10,
        "StartedAt": 1_793_649_940,
        "Labels": {"wp_step": "clone", "wp_uuid": "01M6"},
    }))
    .expect("listing decodes")
}

#[test]
fn exec_sessions_count_toward_their_container_only() {
    let mut sampler = EngineSampler::new(PathBuf::from("/nonexistent"));
    let process = |pid: ProcessId, parent_pid: ProcessId, resident_bytes: u64| ProcessSample {
        pid,
        parent: ProcessParent::Spawned(parent_pid),
        spent_ticks: 0,
        resident: ByteSize::b(resident_bytes),
    };
    let host_processes = HostProcesses {
        cgroup_memory_of: |_| None,
        process_table: ProcessTable::from_iter([
            process(ProcessId::known(9), ProcessId::known(1), 100),
            process(ProcessId::known(10), ProcessId::known(9), 140),
            process(ProcessId::known(20), ProcessId::known(1), 100),
            process(ProcessId::known(21), ProcessId::known(20), 1_000_000),
            process(ProcessId::known(30), ProcessId::known(1), 100),
            process(ProcessId::known(31), ProcessId::known(30), 5_000_000),
        ]),
        conmon_sessions: ConmonSessions::from_iter([
            (
                ProcessId::known(9),
                vec!["conmon".to_owned(), "-c".to_owned(), "abc".to_owned()],
            ),
            (
                ProcessId::known(20),
                vec![
                    "conmon".to_owned(),
                    "-c".to_owned(),
                    "abc".to_owned(),
                    "--exec".to_owned(),
                ],
            ),
            (
                ProcessId::known(30),
                vec!["conmon".to_owned(), "-c".to_owned(), "other".to_owned()],
            ),
        ]),
    };
    let measured = sampler.measured(&[listed_step_container()], &host_processes, Instant::now());
    assert_eq!(
        measured.containers[0].resident_memory,
        ByteSize::b(100 + 140 + 100 + 1_000_000)
    );
}

#[test]
fn a_shrinking_tree_never_reports_negative_load() {
    let mut sampler = EngineSampler::new(PathBuf::from("/nonexistent"));
    let started = Instant::now();
    let sample_with_ticks = |spent_ticks| {
        processes_without_conmon([ProcessSample {
            pid: ProcessId::known(10),
            parent: ProcessParent::Spawned(ProcessId::known(1)),
            spent_ticks,
            resident: ByteSize::b(0),
        }])
    };
    sampler.measured(&[listed_step_container()], &sample_with_ticks(500), started);
    let shrunk = sampler.measured(
        &[listed_step_container()],
        &sample_with_ticks(100),
        started + Duration::from_secs(5),
    );
    assert_eq!(
        shrunk.containers[0].cpu_load,
        ProcessTreeCpuLoad::BusyShare(Ratio::new::<percent>(0.0))
    );
}
