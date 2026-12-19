use std::{cmp::Ordering, fmt, num::ParseIntError, str::FromStr};

use procfs::{
    ProcError,
    process::{Process, Stat, Status},
};
use rustix::process::{Pid, Uid, getpid};
use serde::{Deserialize, Deserializer, Serialize, Serializer, de};
use zbus::{Signature, zvariant::Type};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ProcessId(Pid);

impl ProcessId {
    #[must_use]
    pub fn current() -> Self {
        ProcessId(getpid())
    }

    #[must_use]
    #[expect(
        clippy::disallowed_methods,
        reason = "ProcessId and UserId own the conversion between typed and raw kernel ids"
    )]
    pub const fn known(kernel_pid: i32) -> Self {
        match Pid::from_raw(kernel_pid) {
            Some(process) => ProcessId(process),
            None => panic!("a known process id is positive"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("{0} is not a process id")]
pub struct NotAProcessId(i64);

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ProcessIdParseError {
    #[error("unparsable process id: {0}")]
    Unparsable(#[from] ParseIntError),
    #[error(transparent)]
    NotAProcessId(#[from] NotAProcessId),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ProcessParent {
    Spawned(ProcessId),
    Kernel,
}

impl TryFrom<i32> for ProcessId {
    type Error = NotAProcessId;

    #[expect(
        clippy::disallowed_methods,
        reason = "ProcessId and UserId own the conversion between typed and raw kernel ids"
    )]
    fn try_from(raw_pid: i32) -> Result<Self, NotAProcessId> {
        if raw_pid < 0 {
            return Err(NotAProcessId(raw_pid.into()));
        }
        Pid::from_raw(raw_pid)
            .map(ProcessId)
            .ok_or(NotAProcessId(raw_pid.into()))
    }
}

impl TryFrom<u32> for ProcessId {
    type Error = NotAProcessId;

    fn try_from(raw_pid: u32) -> Result<Self, NotAProcessId> {
        let signed_pid = i32::try_from(raw_pid).map_err(|_| NotAProcessId(raw_pid.into()))?;
        ProcessId::try_from(signed_pid)
    }
}

impl From<&Stat> for ProcessId {
    fn from(stat: &Stat) -> Self {
        ProcessId::try_from(stat.pid).expect("the kernel reports positive process ids")
    }
}

impl From<&Status> for ProcessId {
    fn from(status: &Status) -> Self {
        ProcessId::try_from(status.pid).expect("the kernel reports positive process ids")
    }
}

impl From<&Process> for ProcessId {
    fn from(process: &Process) -> Self {
        ProcessId::try_from(process.pid).expect("procfs opens positive process ids")
    }
}

impl From<&Stat> for ProcessParent {
    fn from(stat: &Stat) -> Self {
        match stat.ppid {
            0 => ProcessParent::Kernel,
            parent_pid => ProcessParent::Spawned(
                ProcessId::try_from(parent_pid).expect("the kernel reports positive parent ids"),
            ),
        }
    }
}

impl From<Pid> for ProcessId {
    fn from(process: Pid) -> Self {
        ProcessId(process)
    }
}

impl From<ProcessId> for Pid {
    fn from(process: ProcessId) -> Self {
        process.0
    }
}

impl From<ProcessId> for i32 {
    #[expect(
        clippy::disallowed_methods,
        reason = "ProcessId and UserId own the conversion between typed and raw kernel ids"
    )]
    fn from(process: ProcessId) -> Self {
        process.0.as_raw_pid()
    }
}

impl From<ProcessId> for u32 {
    #[expect(
        clippy::disallowed_methods,
        reason = "ProcessId and UserId own the conversion between typed and raw kernel ids"
    )]
    fn from(process: ProcessId) -> Self {
        process.0.as_raw_pid().cast_unsigned()
    }
}

impl TryFrom<ProcessId> for Process {
    type Error = ProcError;

    #[expect(
        clippy::disallowed_methods,
        reason = "ProcessId and UserId own the conversion between typed and raw kernel ids"
    )]
    fn try_from(process: ProcessId) -> Result<Self, ProcError> {
        Process::new(process.0.as_raw_pid())
    }
}

impl Ord for ProcessId {
    #[expect(
        clippy::disallowed_methods,
        reason = "ProcessId and UserId own the conversion between typed and raw kernel ids"
    )]
    fn cmp(&self, other: &Self) -> Ordering {
        self.0.as_raw_pid().cmp(&other.0.as_raw_pid())
    }
}

impl PartialOrd for ProcessId {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl FromStr for ProcessId {
    type Err = ProcessIdParseError;

    fn from_str(process_text: &str) -> Result<Self, ProcessIdParseError> {
        Ok(ProcessId::try_from(process_text.parse::<i32>()?)?)
    }
}

impl fmt::Display for ProcessId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}

impl Serialize for ProcessId {
    #[expect(
        clippy::disallowed_methods,
        reason = "ProcessId and UserId own the conversion between typed and raw kernel ids"
    )]
    fn serialize<Wire: Serializer>(&self, serializer: Wire) -> Result<Wire::Ok, Wire::Error> {
        serializer.serialize_i32(self.0.as_raw_pid())
    }
}

impl<'de> Deserialize<'de> for ProcessId {
    fn deserialize<Wire: Deserializer<'de>>(deserializer: Wire) -> Result<Self, Wire::Error> {
        ProcessId::try_from(i32::deserialize(deserializer)?).map_err(de::Error::custom)
    }
}

impl Type for ProcessId {
    const SIGNATURE: &'static Signature = &Signature::I32;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct UserId(Uid);

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("{0} is not a user id")]
pub struct NotAUserId(u32);

impl UserId {
    #[must_use]
    pub const fn known(kernel_uid: u32) -> Self {
        assert!(
            kernel_uid != u32::MAX,
            "a known user id is not the invalid -1"
        );
        UserId(Uid::from_raw_unchecked(kernel_uid))
    }
}

impl From<Uid> for UserId {
    fn from(user: Uid) -> Self {
        UserId(user)
    }
}

impl TryFrom<u32> for UserId {
    type Error = NotAUserId;

    fn try_from(raw_uid: u32) -> Result<Self, NotAUserId> {
        if raw_uid == u32::MAX {
            return Err(NotAUserId(raw_uid));
        }
        Ok(UserId(Uid::from_raw(raw_uid)))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum UserIdParseError {
    #[error("unparsable user id: {0}")]
    Unparsable(#[from] ParseIntError),
    #[error(transparent)]
    NotAUserId(#[from] NotAUserId),
}

impl FromStr for UserId {
    type Err = UserIdParseError;

    fn from_str(user_text: &str) -> Result<Self, UserIdParseError> {
        Ok(UserId::try_from(user_text.parse::<u32>()?)?)
    }
}

impl From<UserId> for Uid {
    fn from(user: UserId) -> Self {
        user.0
    }
}

impl From<UserId> for u32 {
    #[expect(
        clippy::disallowed_methods,
        reason = "ProcessId and UserId own the conversion between typed and raw kernel ids"
    )]
    fn from(user: UserId) -> Self {
        user.0.as_raw()
    }
}

impl Ord for UserId {
    #[expect(
        clippy::disallowed_methods,
        reason = "ProcessId and UserId own the conversion between typed and raw kernel ids"
    )]
    fn cmp(&self, other: &Self) -> Ordering {
        self.0.as_raw().cmp(&other.0.as_raw())
    }
}

impl PartialOrd for UserId {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl fmt::Display for UserId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}
