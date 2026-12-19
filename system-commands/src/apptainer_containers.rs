use rustix::process::{Signal, kill_process};
use sottomano_ctl::system_ids::ProcessId;

use crate::sink_write_errors::GuestPowerError;

pub fn stop_apptainer_container(runtime_pid: ProcessId) -> Result<(), GuestPowerError> {
    kill_process(runtime_pid.into(), Signal::TERM)
        .map_err(|errno| GuestPowerError::Signal { runtime_pid, errno })
}
