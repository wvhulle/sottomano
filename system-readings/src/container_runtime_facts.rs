use std::time::SystemTime;

use bytesize::ByteSize;
use serde::Deserialize;
use sottomano_ctl::system_ids::ProcessId;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContainerMemoryUse {
    Measured(ByteSize),
    Unaccounted,
}

impl From<Option<ByteSize>> for ContainerMemoryUse {
    fn from(cgroup_memory: Option<ByteSize>) -> Self {
        cgroup_memory.map_or(
            ContainerMemoryUse::Unaccounted,
            ContainerMemoryUse::Measured,
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContainerStartTime {
    StartedAt(SystemTime),
    Unrecorded,
}

impl From<Option<SystemTime>> for ContainerStartTime {
    fn from(recorded_start: Option<SystemTime>) -> Self {
        recorded_start.map_or(
            ContainerStartTime::Unrecorded,
            ContainerStartTime::StartedAt,
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(from = "i32")]
pub enum ContainerInitProcess {
    Running(ProcessId),
    #[default]
    Absent,
}

impl From<i32> for ContainerInitProcess {
    fn from(engine_pid: i32) -> Self {
        match engine_pid {
            0 => ContainerInitProcess::Absent,
            init_pid => ContainerInitProcess::Running(
                ProcessId::try_from(init_pid).expect("container engines report positive init pids"),
            ),
        }
    }
}
