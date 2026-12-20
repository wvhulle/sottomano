use std::{
    fmt::{Display, Formatter, Result as FmtResult},
    fs, io,
    num::ParseIntError,
    path::{Path, PathBuf},
    str::FromStr,
};

use procfs::ProcError;
use uom::si::{f64::Frequency, frequency::kilohertz};

use crate::{
    SourcePresence, blocking_background_work::Panicked, source_loops::ChangeWatchFailure,
    system_protocol_clients::shell_command_output,
};

#[derive(Debug, Clone, thiserror::Error)]
pub enum FileReadError {
    #[error("{0} is not present")]
    Missing(&'static str),
    #[error("change watch: {0}")]
    ChangeWatch(#[from] ChangeWatchFailure),
    #[error("cannot read {0}")]
    Unreadable(String),
    #[error("cannot write {path}: {detail}")]
    Unwritable { path: String, detail: String },
    #[error("unexpected contents in {0}")]
    Unparsable(String),
    #[error("statvfs on {mount_point} failed (errno {errno})")]
    Statvfs { mount_point: String, errno: i32 },
    #[error("no {fs_type} filesystem found on {device}")]
    NoFilesystemOn {
        fs_type: &'static str,
        device: String,
    },
    #[error("{0}")]
    Command(#[from] shell_command_output::Error),
    #[error("procfs: {0}")]
    Procfs(ProcfsFailure),
    #[error("kernel report: {0}")]
    KernelReport(#[from] KernelReportError),
    #[error("udev: {0}")]
    Udev(io::ErrorKind),
    #[error("no battery power supply")]
    NoBattery,
    #[error("no cgroup2 filesystem is mounted")]
    NoCgroup2Mount,
    #[error("read panicked")]
    Panicked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ProcfsFailure {
    #[error("permission denied")]
    PermissionDenied,
    #[error("entry not found")]
    NotFound,
    #[error("entry incomplete")]
    Incomplete,
    #[error("read failed: {0}")]
    Io(io::ErrorKind),
    #[error("contents unparsable")]
    Unparsable,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum KernelReportError {
    #[error("meminfo reports no MemAvailable")]
    MemAvailableMissing,
    #[error("meminfo reports more MemAvailable than MemTotal")]
    AvailableAboveTotal,
    #[error("meminfo reports more SwapFree than SwapTotal")]
    SwapFreeAboveTotal,
    #[error("vmstat reports no {0} counter")]
    VmstatCounterMissing(VmstatCounter),
    #[error("vmstat reports a negative {0} counter")]
    VmstatCounterNegative(VmstatCounter),
    #[error("stat reports no {0} ticks")]
    CpuTicksMissing(CpuTickCounter),
    #[error("stat cpu tick counters did not advance")]
    CpuTicksStalled,
    #[error("cpuinfo lists a cpu without a processor number")]
    ProcessorNumberMissing,
    #[error("cpuinfo processor number is invalid: {0}")]
    ProcessorNumberInvalid(#[source] ParseIntError),
    #[error("stat lists {stat_cpus} cpus but cpuinfo lists {cpuinfo_cpus}")]
    OnlineCpusDiffer {
        stat_cpus: usize,
        cpuinfo_cpus: usize,
    },
    #[error("no amd_l3 performance monitoring unit")]
    L3PmuAbsent,
    #[error("no cpu frequency reported")]
    CpuFrequenciesAbsent,
    #[error("block device is gone")]
    BlockDeviceAbsent,
    #[error("block device reports no size")]
    BlockSizeUnreported,
    #[error("block device reports no readable io counters")]
    BlockCountersUnreadable,
    #[error("battery reports no {0}")]
    BatteryAttributeMissing(BatteryAttribute),
    #[error("no amd_x3d_vcache device exposes a cache mode")]
    X3dCacheModeAbsent,
    #[error("amd_x3d_vcache reports an unknown cache mode")]
    X3dCacheModeUnknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BatteryAttribute {
    Status,
    Capacity,
    Energy,
    EnergyFull,
    Power,
}

impl Display for BatteryAttribute {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        formatter.write_str(match self {
            BatteryAttribute::Status => "status",
            BatteryAttribute::Capacity => "capacity",
            BatteryAttribute::Energy => "energy",
            BatteryAttribute::EnergyFull => "full energy",
            BatteryAttribute::Power => "power",
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VmstatCounter {
    PagesSwappedIn,
    PagesSwappedOut,
}

impl VmstatCounter {
    #[must_use]
    pub const fn field_name(self) -> &'static str {
        match self {
            VmstatCounter::PagesSwappedIn => "pswpin",
            VmstatCounter::PagesSwappedOut => "pswpout",
        }
    }
}

impl Display for VmstatCounter {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        formatter.write_str(self.field_name())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CpuTickCounter {
    Iowait,
    Irq,
    Softirq,
    Steal,
    Guest,
    GuestNice,
}

impl Display for CpuTickCounter {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        formatter.write_str(match self {
            CpuTickCounter::Iowait => "iowait",
            CpuTickCounter::Irq => "irq",
            CpuTickCounter::Softirq => "softirq",
            CpuTickCounter::Steal => "steal",
            CpuTickCounter::Guest => "guest",
            CpuTickCounter::GuestNice => "guest_nice",
        })
    }
}

impl From<ProcError> for FileReadError {
    fn from(procfs_failure: ProcError) -> Self {
        FileReadError::Procfs(match procfs_failure {
            ProcError::PermissionDenied(_) => ProcfsFailure::PermissionDenied,
            ProcError::NotFound(_) => ProcfsFailure::NotFound,
            ProcError::Incomplete(_) => ProcfsFailure::Incomplete,
            ProcError::Io(io_failure, _) => ProcfsFailure::Io(io_failure.kind()),
            ProcError::Other(_) | ProcError::InternalError(_) => ProcfsFailure::Unparsable,
        })
    }
}

impl From<Panicked> for FileReadError {
    fn from(Panicked: Panicked) -> Self {
        FileReadError::Panicked
    }
}

pub fn read_field(path: &Path) -> Result<String, FileReadError> {
    fs::read_to_string(path)
        .map(|field_text| field_text.trim().to_string())
        .map_err(|read_failure| {
            FileReadError::Unreadable(format!("{}: {read_failure}", path.display()))
        })
}

pub fn parse_field<T: FromStr>(path: &Path) -> Result<T, FileReadError> {
    read_field(path)?.parse().map_err(|_| unparsable_file(path))
}

#[must_use]
pub fn unparsable_file(path: &Path) -> FileReadError {
    FileReadError::Unparsable(path.display().to_string())
}

#[must_use]
pub fn read_kilohertz(path: impl AsRef<Path>) -> Option<Frequency> {
    read_i64(path).map(|khz| Frequency::new::<kilohertz>(khz as f64))
}

#[must_use]
pub fn list_dir(dir: impl AsRef<Path>) -> Vec<PathBuf> {
    let directory = dir.as_ref();
    let entries = match fs::read_dir(directory) {
        Ok(entries) => entries,
        Err(list_failure) if list_failure.kind() == io::ErrorKind::NotFound => return Vec::new(),
        Err(list_failure) => {
            tracing::warn!(directory = %directory.display(), error = %list_failure, "sysfs: cannot list");
            return Vec::new();
        }
    };
    entries
        .filter_map(|entry| {
            entry
                .inspect_err(|entry_failure| {
                    tracing::warn!(directory = %directory.display(), error = %entry_failure, "sysfs: unreadable entry");
                })
                .ok()
                .map(|entry| entry.path())
        })
        .collect()
}

#[must_use]
pub fn read_trimmed(path: impl AsRef<Path>) -> Option<String> {
    let attribute_path = path.as_ref();
    match fs::read_to_string(attribute_path) {
        Ok(attribute_text) => Some(attribute_text.trim().to_string()),
        Err(read_failure) if read_failure.kind() == io::ErrorKind::NotFound => None,
        Err(read_failure) => {
            tracing::debug!(attribute_path = %attribute_path.display(), error = %read_failure, "sysfs: cannot read");
            None
        }
    }
}

#[must_use]
pub fn read_i64(path: impl AsRef<Path>) -> Option<i64> {
    let attribute_path = path.as_ref();
    let attribute_text = read_trimmed(attribute_path)?;
    attribute_text
        .parse()
        .inspect_err(|parse_failure| {
            tracing::warn!(attribute_path = %attribute_path.display(), ?attribute_text, error = %parse_failure, "sysfs: holds, not an integer");
        })
        .ok()
}

#[must_use]
pub fn uevent_field(uevent: &Path, field: &str) -> Option<String> {
    read_trimmed(uevent)?.lines().find_map(|line| {
        line.strip_prefix(field)?
            .strip_prefix('=')
            .map(str::to_owned)
    })
}

impl From<FileReadError> for SourcePresence {
    fn from(failure: FileReadError) -> Self {
        match failure {
            FileReadError::Missing(_) | FileReadError::NoCgroup2Mount => SourcePresence::Absent,
            _ => SourcePresence::Present,
        }
    }
}
