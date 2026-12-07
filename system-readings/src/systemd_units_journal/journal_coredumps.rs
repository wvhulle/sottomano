use std::{
    fmt::{Display, Formatter, Result as FmtResult},
    io,
    path::PathBuf,
    time::SystemTime,
};

use futures::{Stream, StreamExt, TryStreamExt};
use rustix::process::Signal;
use serde::Deserialize;
use sottomano_toml_config::severity::Severity;
use systemd::journal::{Journal, OpenOptions};

use crate::{
    SnapshotFetch, SnapshotSource,
    delivery_cadence_drivers::DeliveryCadence,
    system_protocol_clients::journal_follow::{
        JournalEvent, JournalFollowError, decode_record, journal_windows,
    },
    systemd_units_journal::{
        SystemdUnitScope,
        journal_record_fields::{CoredumpUnit, JournalPriority, MessageId, OwningUnit},
    },
};

impl SnapshotSource for Vec<CoredumpEntry> {
    type Error = JournalFollowError;
    type StreamInputs = ();

    const NAME: &'static str = "Coredumps";

    fn snapshot_stream(_key: ()) -> impl Stream<Item = SnapshotFetch<Self>> + Send {
        journal_windows::<CoredumpEntry>()
    }

    fn delivery_cadence(&self) -> DeliveryCadence {
        DeliveryCadence::LivePush
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(try_from = "i32")]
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotACoreDumpingSignal {
    signal_number: i32,
}

impl Display for NotACoreDumpingSignal {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        write!(
            formatter,
            "signal {} does not dump core",
            self.signal_number
        )
    }
}

impl TryFrom<i32> for CoreDumpingSignal {
    type Error = NotACoreDumpingSignal;

    fn try_from(number: i32) -> Result<Self, Self::Error> {
        match Signal::from_named_raw(number) {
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
            Some(_) | None => Err(NotACoreDumpingSignal {
                signal_number: number,
            }),
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct CoredumpRecord {
    #[serde(rename = "COREDUMP_COMM")]
    command: String,
    #[serde(rename = "COREDUMP_EXE")]
    executable: PathBuf,
    #[serde(rename = "COREDUMP_SIGNAL")]
    signal: CoreDumpingSignal,
    #[serde(rename = "COREDUMP_PID")]
    pid: i32,
    #[serde(flatten)]
    unit: CoredumpUnit,
    #[serde(rename = "COREDUMP_FILENAME")]
    stored_file: Option<PathBuf>,
    #[serde(rename = "PRIORITY")]
    priority: JournalPriority,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoredumpEntry {
    pub at: SystemTime,
    pub command: String,
    pub executable: PathBuf,
    pub signal: CoreDumpingSignal,
    pub pid: i32,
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
    pub fn coredumpctl_args(&self, inspection: CoredumpInspection) -> Vec<String> {
        let verb = match inspection {
            CoredumpInspection::Info => "info",
            CoredumpInspection::Debug => "debug",
        };
        vec![
            "coredumpctl".to_owned(),
            verb.to_owned(),
            self.pid.to_string(),
        ]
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
                tracing::warn!("coredump of {unit_name}: journal open failed: {error}");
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
                tracing::warn!("coredump of {unit_name}: journal read failed: {error}");
            })
            .ok()??;
        let record = decode_record(record)
            .inspect_err(|error| {
                tracing::warn!("coredump of {unit_name}: malformed record: {error}");
            })
            .ok()?;
        Some(Self::stamped(record, at))
    }
}

impl JournalEvent for CoredumpEntry {
    type Record = CoredumpRecord;

    const NAME: &'static str = "coredump";
    const OPENS_USER_JOURNALS: bool = true;

    fn add_matches(journal: &mut Journal) -> io::Result<()> {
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
