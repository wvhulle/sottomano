use std::{
    fmt::{Display, Formatter, Result as FmtResult},
    io,
    num::ParseIntError,
    str::FromStr,
};

use serde::Deserialize;
use sottomano_toml_config::severity::Severity;
use systemd::journal::Journal;

use crate::systemd_units_journal::{SystemdUnitScope, journal_coredumps::CoredumpOwner};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
#[serde(try_from = "String")]
pub struct MessageId {
    message_uuid: u128,
}

impl MessageId {
    pub const COREDUMP: Self = Self {
        message_uuid: 0xfc2e_22bc_6ee6_47b6_b907_29ab_34a2_50b1,
    };
    pub const KERNEL_OOM_KILL: Self = Self {
        message_uuid: 0xfe6f_aa94_e777_4663_a0da_5271_7891_d8ef,
    };
    pub const OOMD_KILL: Self = Self {
        message_uuid: 0xd989_611b_15e4_4c9d_bf31_e3c8_1256_e4ed,
    };
    pub const SHUTDOWN: Self = Self {
        message_uuid: 0x9826_8866_d1d5_4a49_9c4e_9892_1d93_bc40,
    };
    pub const STARTUP_FINISHED: Self = Self {
        message_uuid: 0xb07a_249c_d024_414a_82dd_00cd_1813_78ff,
    };
    pub const UNIT_STOPPING: Self = Self {
        message_uuid: 0xde5b_426a_63be_47a7_b6ac_3eaa_c82e_2f6f,
    };
    pub const UNIT_STOPPED: Self = Self {
        message_uuid: 0x9d1a_aa27_d601_40bd_9636_5438_aad2_0286,
    };

    const HEX_DIGITS: usize = 32;

    pub fn add_match(self, journal: &mut Journal) -> io::Result<()> {
        journal.match_add("MESSAGE_ID", self.to_string())?;
        Ok(())
    }

    #[must_use]
    pub fn follow_match(self) -> String {
        format!("MESSAGE_ID={self}")
    }
}

impl Display for MessageId {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        write!(
            formatter,
            "{:0width$x}",
            self.message_uuid,
            width = Self::HEX_DIGITS
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MalformedMessageId {
    message_text: String,
}

impl Display for MalformedMessageId {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        write!(
            formatter,
            "message id {:?} is not {} hex digits",
            self.message_text,
            MessageId::HEX_DIGITS
        )
    }
}

impl FromStr for MessageId {
    type Err = MalformedMessageId;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let malformed = || MalformedMessageId {
            message_text: text.to_owned(),
        };
        if text.len() != Self::HEX_DIGITS || !text.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err(malformed());
        }
        u128::from_str_radix(text, 16)
            .map(|message_uuid| Self { message_uuid })
            .map_err(|_| malformed())
    }
}

impl TryFrom<String> for MessageId {
    type Error = MalformedMessageId;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        text.parse()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum JournalTransport {
    Audit,
    Driver,
    Syslog,
    Journal,
    Stdout,
    Kernel,
}

impl JournalTransport {
    fn field_value(self) -> &'static str {
        match self {
            JournalTransport::Audit => "audit",
            JournalTransport::Driver => "driver",
            JournalTransport::Syslog => "syslog",
            JournalTransport::Journal => "journal",
            JournalTransport::Stdout => "stdout",
            JournalTransport::Kernel => "kernel",
        }
    }

    pub fn add_match(self, journal: &mut Journal) -> io::Result<()> {
        journal.match_add("_TRANSPORT", self.field_value())?;
        Ok(())
    }
}

pub fn disjunctive_journal_matches(
    matches: impl IntoIterator<Item = String>,
) -> impl Iterator<Item = String> {
    matches
        .into_iter()
        .enumerate()
        .flat_map(|(index, matcher)| {
            (index > 0)
                .then(|| String::from("+"))
                .into_iter()
                .chain([matcher])
        })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum JournalPriority {
    Emergency,
    Alert,
    Critical,
    Error,
    Warning,
    Notice,
    Info,
    Debug,
}

impl JournalPriority {
    const MOST_URGENT_FIRST: [Self; 8] = [
        JournalPriority::Emergency,
        JournalPriority::Alert,
        JournalPriority::Critical,
        JournalPriority::Error,
        JournalPriority::Warning,
        JournalPriority::Notice,
        JournalPriority::Info,
        JournalPriority::Debug,
    ];

    #[must_use]
    pub fn severity(self) -> Severity {
        match self {
            JournalPriority::Emergency | JournalPriority::Alert | JournalPriority::Critical => {
                Severity::Critical
            }
            JournalPriority::Error | JournalPriority::Warning => Severity::Warning,
            JournalPriority::Notice => Severity::Normal,
            JournalPriority::Info | JournalPriority::Debug => Severity::Quiet,
        }
    }

    pub fn match_this_urgent_or_more(self, journal: &mut Journal) -> io::Result<()> {
        for (number, priority) in Self::MOST_URGENT_FIRST.into_iter().enumerate() {
            if priority > self {
                break;
            }
            journal.match_add("PRIORITY", number.to_string())?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UnknownSyslogLevel {
    NotANumber(ParseIntError),
    BeyondDebug { level_number: u8 },
}

impl Display for UnknownSyslogLevel {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        match self {
            UnknownSyslogLevel::NotANumber(parse_error) => {
                write!(formatter, "syslog level is not a number: {parse_error}")
            }
            UnknownSyslogLevel::BeyondDebug { level_number } => {
                write!(formatter, "syslog level {level_number} is beyond debug")
            }
        }
    }
}

impl FromStr for JournalPriority {
    type Err = UnknownSyslogLevel;

    fn from_str(level_text: &str) -> Result<Self, UnknownSyslogLevel> {
        let level_number: u8 = level_text.parse().map_err(UnknownSyslogLevel::NotANumber)?;
        Self::MOST_URGENT_FIRST
            .get(usize::from(level_number))
            .copied()
            .ok_or(UnknownSyslogLevel::BeyondDebug { level_number })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OwningUnit {
    System(String),
    User(String),
}

#[derive(Debug, Clone, Deserialize)]
pub struct LoggingUnit {
    #[serde(rename = "_SYSTEMD_UNIT")]
    system: Option<String>,
    #[serde(rename = "_SYSTEMD_USER_UNIT")]
    user: Option<String>,
}

impl LoggingUnit {
    #[must_use]
    pub fn owning_unit(self) -> Option<OwningUnit> {
        OwningUnit::innermost_owning_unit(self.system, self.user)
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct SubjectUnit {
    #[serde(rename = "UNIT")]
    system: Option<String>,
    #[serde(rename = "USER_UNIT")]
    user: Option<String>,
}

impl SubjectUnit {
    #[must_use]
    pub fn owning_unit(self) -> Option<OwningUnit> {
        OwningUnit::innermost_owning_unit(self.system, self.user)
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct CoredumpUnit {
    #[serde(rename = "COREDUMP_UNIT")]
    system: Option<String>,
    #[serde(rename = "COREDUMP_USER_UNIT")]
    user: Option<String>,
}

impl CoredumpUnit {
    #[must_use]
    pub fn coredump_owner(self) -> CoredumpOwner {
        OwningUnit::innermost_owning_unit(self.system, self.user)
            .map_or(CoredumpOwner::OutsideUnits, CoredumpOwner::Unit)
    }
}

impl OwningUnit {
    fn innermost_owning_unit(system: Option<String>, user: Option<String>) -> Option<Self> {
        user.map(OwningUnit::User)
            .or_else(|| system.map(OwningUnit::System))
    }

    #[must_use]
    pub fn name(&self) -> &str {
        match self {
            OwningUnit::System(name) | OwningUnit::User(name) => name,
        }
    }

    #[must_use]
    pub const fn unit_scope(&self) -> SystemdUnitScope {
        match self {
            OwningUnit::System(_) => SystemdUnitScope::SystemWide,
            OwningUnit::User(_) => SystemdUnitScope::UserSession,
        }
    }

    #[must_use]
    pub fn logged_by_match(&self) -> String {
        match self {
            OwningUnit::System(name) => format!("_SYSTEMD_UNIT={name}"),
            OwningUnit::User(name) => format!("_SYSTEMD_USER_UNIT={name}"),
        }
    }
}
