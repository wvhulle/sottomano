use std::{
    fs, io,
    path::{Path, PathBuf},
};

use bytesize::ByteSize;
use sottomano_ctl::system_ids::ProcessId;

pub const CGROUP_ROOT: &str = "/sys/fs/cgroup";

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
                    tracing::warn!(
                        "cgroup memory: invalid event line {event_line:?}: {parse_failure}"
                    );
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
            tracing::warn!(
                "cgroup memory: cannot read {}: {read_failure}",
                file_path.display()
            );
            None
        }
    }
}

fn parsed_byte_count(byte_count_text: &str, file_role: &str) -> Option<ByteSize> {
    byte_count_text
        .trim()
        .parse()
        .inspect_err(|parse_failure| {
            tracing::warn!(
                "cgroup memory: invalid {file_role} {byte_count_text:?}: {parse_failure}"
            );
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
                    tracing::warn!(
                        "cgroup memory: invalid pressure average {average_text:?}: {parse_failure}"
                    );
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

fn unified_cgroup_path(proc_cgroup_text: &str) -> Option<&str> {
    proc_cgroup_text
        .lines()
        .find_map(|cgroup_line| cgroup_line.strip_prefix("0::"))
}

#[must_use]
pub fn cgroup_directory_of_process(pid: ProcessId) -> Option<PathBuf> {
    let proc_cgroup_text = fs::read_to_string(format!("/proc/{pid}/cgroup"))
        .inspect_err(|read_failure| {
            tracing::debug!("cgroup of process {pid} unreadable: {read_failure}");
        })
        .ok()?;
    let cgroup_path = unified_cgroup_path(&proc_cgroup_text)?;
    Some(Path::new(CGROUP_ROOT).join(cgroup_path.trim_start_matches('/')))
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
