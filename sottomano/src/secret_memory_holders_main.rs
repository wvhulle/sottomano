use std::io::{self, Write};

use procfs::{
    ProcError, ProcResult,
    process::{MMapPath, MemoryMap, Process, all_processes},
};
use sottomano_system_ids::ProcessId;

const SECRET_MEMORY_MARKER: &str = "secretmem";

fn main() -> ProcResult<()> {
    let holder_pids = all_processes()?
        .map(secret_memory_holder)
        .filter_map(Result::transpose)
        .collect::<ProcResult<Vec<ProcessId>>>()?;
    let mut standard_output = io::stdout().lock();
    holder_pids
        .iter()
        .try_for_each(|holder_pid| writeln!(standard_output, "{holder_pid}"))?;
    Ok(())
}

fn secret_memory_holder(listed_process: ProcResult<Process>) -> ProcResult<Option<ProcessId>> {
    let process = match listed_process {
        Err(ProcError::NotFound(_)) => return Ok(None),
        listed => listed?,
    };
    let memory_maps = match process.maps() {
        Err(ProcError::NotFound(_)) => return Ok(None),
        read => read?,
    };
    Ok(memory_maps
        .iter()
        .any(maps_secret_memory)
        .then(|| ProcessId::from(&process)))
}

fn maps_secret_memory(memory_map: &MemoryMap) -> bool {
    let MMapPath::Path(mapped_path) = &memory_map.pathname else {
        return false;
    };
    mapped_path.to_str().is_some_and(|mapped_text| {
        mapped_text.contains(SECRET_MEMORY_MARKER) && mapped_text.matches('/').count() <= 1
    })
}
