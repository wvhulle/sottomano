use std::{
    fmt::{Display, Formatter, Result as FmtResult},
    io,
    num::ParseIntError,
    path::PathBuf,
    str::FromStr,
    time::SystemTime,
};

use futures::{Stream, StreamExt};
use rustix::process::Signal;
use serde::Deserialize;
use serde_with::{DisplayFromStr, serde_as};
use sottomano_compositor_model::program_launches::ProgramLaunch;
use sottomano_system_ids::ProcessId;
use sottomano_toml_config::severity::Severity;
use systemd::journal::{Journal, OpenOptions};

use crate::{
    ReadCadence, Source,
    system_protocol_clients::{
        journal_follow::{JournalEvent, JournalFollowError, journal_windows},
        text_field_records::decode_text_fields,
    },
    systemd_units_journal::{
        SystemdUnitScope,
        journal_record_fields::{CoredumpUnit, JournalPriority, MessageId, OwningUnit},
    },
};

#[derive(Debug, Clone, Hash)]
pub struct CoredumpEntriesSource;

impl Source for CoredumpEntriesSource {
    type Value = Vec<CoredumpEntry>;
    type SourceError = JournalFollowError;

    const NAME: &'static str = "Coredumps";

    fn read_values(
        self,
    ) -> impl Stream<Item = Result<Vec<CoredumpEntry>, Self::SourceError>> + Send + 'static {
        journal_windows::<CoredumpEntry>(()).fuse()
    }

    fn read_cadence(_value: &Self::Value) -> ReadCadence {
        ReadCadence::Pushed
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoreDumpingSignal {
    Quit,
    Illegal,
    Trap,
    Abort,
    Bus,
    FloatingPoint,
    Segfault,
    BadSyscall,
    CpuLimit,
    FileSizeLimit,
}

impl CoreDumpingSignal {
    fn name(self) -> &'static str {
        match self {
            CoreDumpingSignal::Quit => "SIGQUIT",
            CoreDumpingSignal::Illegal => "SIGILL",
            CoreDumpingSignal::Trap => "SIGTRAP",
            CoreDumpingSignal::Abort => "SIGABRT",
            CoreDumpingSignal::Bus => "SIGBUS",
            CoreDumpingSignal::FloatingPoint => "SIGFPE",
            CoreDumpingSignal::Segfault => "SIGSEGV",
            CoreDumpingSignal::BadSyscall => "SIGSYS",
            CoreDumpingSignal::CpuLimit => "SIGXCPU",
            CoreDumpingSignal::FileSizeLimit => "SIGXFSZ",
        }
    }
}

impl Display for CoreDumpingSignal {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        formatter.write_str(self.name())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotACoreDumpingSignal {
    NotANumber(ParseIntError),
    NoCoreDump { signal_number: i32 },
}

impl Display for NotACoreDumpingSignal {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        match self {
            NotACoreDumpingSignal::NotANumber(parse_error) => {
                write!(formatter, "signal is not a number: {parse_error}")
            }
            NotACoreDumpingSignal::NoCoreDump { signal_number } => {
                write!(formatter, "signal {signal_number} does not dump core")
            }
        }
    }
}

impl FromStr for CoreDumpingSignal {
    type Err = NotACoreDumpingSignal;

    fn from_str(signal_text: &str) -> Result<Self, Self::Err> {
        let signal_number: i32 = signal_text
            .parse()
            .map_err(NotACoreDumpingSignal::NotANumber)?;
        match Signal::from_named_raw(signal_number) {
            Some(Signal::QUIT) => Ok(CoreDumpingSignal::Quit),
            Some(Signal::ILL) => Ok(CoreDumpingSignal::Illegal),
            Some(Signal::TRAP) => Ok(CoreDumpingSignal::Trap),
            Some(Signal::ABORT) => Ok(CoreDumpingSignal::Abort),
            Some(Signal::BUS) => Ok(CoreDumpingSignal::Bus),
            Some(Signal::FPE) => Ok(CoreDumpingSignal::FloatingPoint),
            Some(Signal::SEGV) => Ok(CoreDumpingSignal::Segfault),
            Some(Signal::SYS) => Ok(CoreDumpingSignal::BadSyscall),
            Some(Signal::XCPU) => Ok(CoreDumpingSignal::CpuLimit),
            Some(Signal::XFSZ) => Ok(CoreDumpingSignal::FileSizeLimit),
            Some(_) | None => Err(NotACoreDumpingSignal::NoCoreDump { signal_number }),
        }
    }
}

#[serde_as]
#[derive(Debug, Deserialize)]
pub struct CoredumpRecord {
    #[serde(rename = "COREDUMP_COMM")]
    command: String,
    #[serde(rename = "COREDUMP_EXE")]
    executable: PathBuf,
    #[serde(rename = "COREDUMP_SIGNAL")]
    #[serde_as(as = "DisplayFromStr")]
    signal: CoreDumpingSignal,
    #[serde(rename = "COREDUMP_PID")]
    #[serde_as(as = "DisplayFromStr")]
    pid: ProcessId,
    #[serde(flatten)]
    unit: CoredumpUnit,
    #[serde(rename = "COREDUMP_FILENAME")]
    stored_file: Option<PathBuf>,
    #[serde(rename = "PRIORITY")]
    #[serde_as(as = "DisplayFromStr")]
    priority: JournalPriority,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoredumpEntry {
    pub at: SystemTime,
    pub command: String,
    pub executable: PathBuf,
    pub signal: CoreDumpingSignal,
    pub pid: ProcessId,
    pub unit: CoredumpOwner,
    pub core_file: CoreFileStorage,
    pub severity: Severity,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CoredumpOwner {
    Unit(OwningUnit),
    OutsideUnits,
}

impl CoredumpOwner {
    #[must_use]
    pub const fn unit_scope(&self) -> SystemdUnitScope {
        match self {
            CoredumpOwner::Unit(unit) => unit.unit_scope(),
            CoredumpOwner::OutsideUnits => SystemdUnitScope::SystemWide,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CoreFileStorage {
    OnDisk(PathBuf),
    NotOnDisk,
}

impl CoredumpEntry {
    fn stamped(record: CoredumpRecord, at: SystemTime) -> Self {
        CoredumpEntry {
            at,
            command: record.command,
            executable: record.executable,
            signal: record.signal,
            pid: record.pid,
            unit: record.unit.coredump_owner(),
            core_file: record
                .stored_file
                .map_or(CoreFileStorage::NotOnDisk, CoreFileStorage::OnDisk),
            severity: record.priority.severity(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoredumpInspection {
    Info,
    Debug,
}

impl CoredumpEntry {
    #[must_use]
    pub fn coredumpctl_launch(&self, inspection: CoredumpInspection) -> ProgramLaunch {
        let verb = match inspection {
            CoredumpInspection::Info => "info",
            CoredumpInspection::Debug => "debug",
        };
        ProgramLaunch::new("coredumpctl", [verb.to_owned(), self.pid.to_string()])
    }

    #[must_use]
    pub fn latest_of_unit(unit_scope: SystemdUnitScope, unit_name: &str) -> Option<Self> {
        let unit_field = match unit_scope {
            SystemdUnitScope::UserSession => "COREDUMP_USER_UNIT",
            SystemdUnitScope::SystemWide => "COREDUMP_UNIT",
        };
        let mut journal = OpenOptions::default()
            .system(true)
            .current_user(unit_scope == SystemdUnitScope::UserSession)
            .open()
            .inspect_err(|error| {
                tracing::warn!(%unit_name, %error, "coredump: journal open failed");
            })
            .ok()?;
        let mut latest_entry = || -> io::Result<_> {
            MessageId::COREDUMP.add_match(&mut journal)?;
            journal.match_add(unit_field, unit_name)?;
            journal.seek_tail()?;
            let Some(record) = journal.previous_entry()? else {
                return Ok(None);
            };
            Ok(Some((record, journal.timestamp()?)))
        };
        let (record, at) = latest_entry()
            .inspect_err(|error| {
                tracing::warn!(%unit_name, %error, "coredump: journal read failed");
            })
            .ok()??;
        let record = decode_text_fields(record)
            .inspect_err(|error| {
                tracing::warn!(%unit_name, %error, "coredump: malformed record");
            })
            .ok()?;
        Some(Self::stamped(record, at))
    }
}

impl JournalEvent for CoredumpEntry {
    type Record = CoredumpRecord;
    type MatchInputs = ();

    const NAME: &'static str = "coredump";
    const OPENS_USER_JOURNALS: bool = true;

    fn add_matches(journal: &mut Journal, (): &()) -> io::Result<()> {
        MessageId::COREDUMP.add_match(journal)
    }

    fn admit(record: CoredumpRecord, at: SystemTime) -> Option<Self> {
        Some(Self::stamped(record, at))
    }

    fn at(&self) -> SystemTime {
        self.at
    }
}

impl CoredumpEntry {
    pub fn follow_log_args() -> Vec<String> {
        ["-b", "-f", "-n", "all"]
            .map(String::from)
            .into_iter()
            .chain([MessageId::COREDUMP.follow_match()])
            .collect()
    }
}
