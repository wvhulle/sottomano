use std::{
    fs, io,
    path::{Path, PathBuf},
};

use bytesize::ByteSize;
use procfs::process::Process;
use sottomano_system_ids::ProcessId;

const CGROUP2_FILESYSTEM: &str = "cgroup2";

#[must_use]
pub fn cgroup2_root() -> Option<PathBuf> {
    let mounts = Process::myself()
        .and_then(|process| process.mountinfo())
        .inspect_err(|mountinfo_failure| {
            tracing::warn!(error = %mountinfo_failure, "cgroups: cannot read own mounts");
        })
        .ok()?;
    let cgroup2_mount = mounts
        .into_iter()
        .find(|mount| mount.fs_type == CGROUP2_FILESYSTEM);
    if cgroup2_mount.is_none() {
        tracing::debug!("cgroups: no cgroup2 filesystem is mounted");
    }
    cgroup2_mount.map(|mount| mount.mount_point)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemoryBound {
    Unbounded,
    Bytes(ByteSize),
}

impl MemoryBound {
    #[must_use]
    pub const fn bytes(self) -> Option<ByteSize> {
        match self {
            MemoryBound::Unbounded => None,
            MemoryBound::Bytes(bound_bytes) => Some(bound_bytes),
        }
    }

    fn parsed(bound_text: &str) -> Option<Self> {
        match bound_text.trim() {
            "max" => Some(MemoryBound::Unbounded),
            byte_count => parsed_byte_count(byte_count, "memory bound").map(MemoryBound::Bytes),
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MemoryEventCounts {
    pub throttled_at_high: u64,
    pub reached_max: u64,
    pub oom_kills: u64,
}

impl MemoryEventCounts {
    fn parsed(events_text: &str) -> Self {
        let mut event_counts = MemoryEventCounts::default();
        for event_line in events_text.lines() {
            let Some((event_name, event_count)) = event_line.split_once(' ') else {
                continue;
            };
            let event_count = match event_count.trim().parse() {
                Ok(event_count) => event_count,
                Err(parse_failure) => {
                    tracing::warn!(?event_line, error = %parse_failure, "cgroup memory: invalid event line");
                    continue;
                }
            };
            match event_name {
                "high" => event_counts.throttled_at_high = event_count,
                "max" => event_counts.reached_max = event_count,
                "oom_kill" => event_counts.oom_kills = event_count,
                _ => {}
            }
        }
        event_counts
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwapUsage {
    Accounted(ByteSize),
    NotAccounted,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MemoryPressure {
    StalledPercent(f64),
    NotReported,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CgroupMemorySample {
    pub current: ByteSize,
    pub high: MemoryBound,
    pub max: MemoryBound,
    pub swap_current: SwapUsage,
    pub swap_max: MemoryBound,
    pub stalled_percent_last_ten_seconds: MemoryPressure,
    pub event_counts: MemoryEventCounts,
}

impl CgroupMemorySample {
    #[must_use]
    pub fn is_limited(&self) -> bool {
        self.limit().is_some()
    }

    #[must_use]
    pub fn limit(&self) -> Option<ByteSize> {
        self.max.bytes().or(self.high.bytes())
    }

    #[must_use]
    pub fn exceeds_high(&self) -> bool {
        self.high
            .bytes()
            .is_some_and(|high_bytes| self.current > high_bytes)
    }
}

fn read_text(cgroup_directory: &Path, file_name: &str) -> Option<String> {
    let file_path = cgroup_directory.join(file_name);
    match fs::read_to_string(&file_path) {
        Ok(file_text) => Some(file_text),
        Err(read_failure) if read_failure.kind() == io::ErrorKind::NotFound => None,
        Err(read_failure) => {
            tracing::warn!(file_path = %file_path.display(), error = %read_failure, "cgroup memory: cannot read");
            None
        }
    }
}

fn parsed_byte_count(byte_count_text: &str, file_role: &str) -> Option<ByteSize> {
    byte_count_text
        .trim()
        .parse()
        .inspect_err(|parse_failure| {
            tracing::warn!(%file_role, ?byte_count_text, error = %parse_failure, "cgroup memory: invalid");
        })
        .ok()
        .map(ByteSize::b)
}

fn read_bound(cgroup_directory: &Path, file_name: &str) -> MemoryBound {
    read_text(cgroup_directory, file_name)
        .as_deref()
        .and_then(MemoryBound::parsed)
        .unwrap_or(MemoryBound::Unbounded)
}

fn parsed_some_average_ten_seconds(pressure_text: &str) -> Option<f64> {
    pressure_text
        .lines()
        .find_map(|pressure_line| pressure_line.strip_prefix("some "))?
        .split_whitespace()
        .find_map(|pressure_field| pressure_field.strip_prefix("avg10="))
        .and_then(|average_text| {
            average_text
                .parse()
                .inspect_err(|parse_failure| {
                    tracing::warn!(?average_text, error = %parse_failure, "cgroup memory: invalid pressure average");
                })
                .ok()
        })
}

fn read_swap_usage(cgroup_directory: &Path) -> SwapUsage {
    read_text(cgroup_directory, "memory.swap.current")
        .and_then(|swap_text| parsed_byte_count(&swap_text, "memory.swap.current"))
        .map_or(SwapUsage::NotAccounted, SwapUsage::Accounted)
}

fn read_memory_pressure(cgroup_directory: &Path) -> MemoryPressure {
    read_text(cgroup_directory, "memory.pressure")
        .as_deref()
        .and_then(parsed_some_average_ten_seconds)
        .map_or(MemoryPressure::NotReported, MemoryPressure::StalledPercent)
}

#[must_use]
pub fn read_cgroup_memory(cgroup_directory: &Path) -> Option<CgroupMemorySample> {
    let current = parsed_byte_count(
        &read_text(cgroup_directory, "memory.current")?,
        "memory.current",
    )?;
    Some(CgroupMemorySample {
        current,
        high: read_bound(cgroup_directory, "memory.high"),
        max: read_bound(cgroup_directory, "memory.max"),
        swap_current: read_swap_usage(cgroup_directory),
        swap_max: read_bound(cgroup_directory, "memory.swap.max"),
        stalled_percent_last_ten_seconds: read_memory_pressure(cgroup_directory),
        event_counts: read_text(cgroup_directory, "memory.events")
            .as_deref()
            .map(MemoryEventCounts::parsed)
            .unwrap_or_default(),
    })
}

#[must_use]
pub fn cgroup_directory_of_process(pid: ProcessId) -> Option<PathBuf> {
    let cgroups = Process::try_from(pid)
        .and_then(|process| process.cgroups())
        .inspect_err(|cgroups_failure| {
            tracing::debug!(%pid, error = %cgroups_failure, "cgroup of process unreadable");
        })
        .ok()?;
    let unified_cgroup = cgroups
        .into_iter()
        .find(|cgroup| cgroup.hierarchy == 0 && cgroup.controllers.is_empty())?;
    Some(cgroup2_root()?.join(unified_cgroup.pathname.trim_start_matches('/')))
}

#[must_use]
pub fn unit_cgroup_enclosing(cgroup_directory: &Path) -> Option<&Path> {
    let is_slice = |directory: &Path| {
        directory
            .file_name()
            .is_some_and(|directory_name| directory_name.as_encoded_bytes().ends_with(b".slice"))
    };
    cgroup_directory
        .ancestors()
        .find(|ancestor| !is_slice(ancestor) && ancestor.parent().is_some_and(is_slice))
}

#[must_use]
pub fn unit_memory_of_process(pid: ProcessId) -> Option<ByteSize> {
    let process_cgroup = cgroup_directory_of_process(pid)?;
    let unit_cgroup = unit_cgroup_enclosing(&process_cgroup)?;
    read_cgroup_memory(unit_cgroup).map(|sample| sample.current)
}

#[must_use]
pub fn unit_working_set_of_process(pid: ProcessId) -> Option<ByteSize> {
    let process_cgroup = cgroup_directory_of_process(pid)?;
    let unit_cgroup = unit_cgroup_enclosing(&process_cgroup)?;
    let current = read_cgroup_memory(unit_cgroup)?.current;
    let inactive_file = read_text(unit_cgroup, "memory.stat")
        .as_deref()
        .and_then(inactive_file_bytes)
        .unwrap_or_default();
    Some(
        current
            .as_u64()
            .checked_sub(inactive_file)
            .map_or(current, ByteSize::b),
    )
}

fn inactive_file_bytes(memory_stat_text: &str) -> Option<u64> {
    memory_stat_text.lines().find_map(|stat_line| {
        parsed_byte_count(stat_line.strip_prefix("inactive_file ")?, "inactive_file")
            .map(|inactive_file| inactive_file.as_u64())
    })
}

#[cfg(test)]
mod tests {

    use super::inactive_file_bytes;

    #[test]
    fn the_working_set_leaves_out_inactive_file_cache() {
        assert_eq!(
            inactive_file_bytes("anon 4096\nfile 8192\ninactive_file 6144\nactive_file 2048\n"),
            Some(6144)
        );
        assert_eq!(inactive_file_bytes("anon 4096\n"), None);
    }
}
