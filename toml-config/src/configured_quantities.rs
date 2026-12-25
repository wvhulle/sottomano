use std::{error::Error, fmt, num::ParseFloatError, str::FromStr, time::Duration};

use bytesize::ByteSize;
use chrono::TimeDelta;
use serde::{Deserialize, Serialize};
use uom::si::{f64::Power, power::watt};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize, Serialize)]
#[serde(transparent)]
pub struct ConfiguredDuration {
    #[serde(with = "crate::friendly_duration")]
    length: Duration,
}

impl From<Duration> for ConfiguredDuration {
    fn from(length: Duration) -> Self {
        Self { length }
    }
}

impl From<ConfiguredDuration> for Duration {
    fn from(configured: ConfiguredDuration) -> Self {
        configured.length
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize, Serialize)]
#[serde(transparent)]
pub struct ConfiguredTimeDelta {
    #[serde(with = "crate::friendly_time_delta")]
    length: TimeDelta,
}

impl From<TimeDelta> for ConfiguredTimeDelta {
    fn from(length: TimeDelta) -> Self {
        Self { length }
    }
}

impl From<ConfiguredTimeDelta> for TimeDelta {
    fn from(configured: ConfiguredTimeDelta) -> Self {
        configured.length
    }
}

#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Deserialize, Serialize)]
#[serde(try_from = "String", into = "String")]
pub struct ConfiguredPower(Power);

impl ConfiguredPower {
    #[must_use]
    pub fn known(whole_watts: u32) -> Self {
        Self(Power::new::<watt>(f64::from(whole_watts)))
    }
}

impl From<ConfiguredPower> for Power {
    fn from(configured: ConfiguredPower) -> Self {
        configured.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PowerParseError {
    MissingWattUnit(String),
    NotANumber(String, ParseFloatError),
    OutOfRange(String),
}

impl fmt::Display for PowerParseError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingWattUnit(text) => write!(
                formatter,
                "{text:?} needs a unit: write it in watts, as \"10W\""
            ),
            Self::NotANumber(text, error) => write!(formatter, "{text:?} is not a number: {error}"),
            Self::OutOfRange(text) => {
                write!(formatter, "\"{text}W\" is not a power of zero or more")
            }
        }
    }
}

impl Error for PowerParseError {}

impl FromStr for ConfiguredPower {
    type Err = PowerParseError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let trimmed = text.trim();
        let number = trimmed
            .strip_suffix('W')
            .ok_or_else(|| PowerParseError::MissingWattUnit(trimmed.to_owned()))?
            .trim();
        let watt_count = number
            .parse::<f64>()
            .map_err(|error| PowerParseError::NotANumber(number.to_owned(), error))?;
        if watt_count.is_finite() && watt_count >= 0.0 {
            Ok(Self(Power::new::<watt>(watt_count)))
        } else {
            Err(PowerParseError::OutOfRange(number.to_owned()))
        }
    }
}

impl TryFrom<String> for ConfiguredPower {
    type Error = PowerParseError;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        text.parse()
    }
}

impl From<ConfiguredPower> for String {
    fn from(configured: ConfiguredPower) -> Self {
        format!("{}W", configured.0.get::<watt>())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(try_from = "String", into = "String")]
pub struct ConfiguredByteSize(ByteSize);

impl From<ByteSize> for ConfiguredByteSize {
    fn from(size: ByteSize) -> Self {
        Self(size)
    }
}

impl From<ConfiguredByteSize> for ByteSize {
    fn from(configured: ConfiguredByteSize) -> Self {
        configured.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ByteSizeParseError {
    MissingByteUnit(String),
    Malformed(String, String),
}

impl fmt::Display for ByteSizeParseError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingByteUnit(text) => {
                write!(formatter, "{text:?} needs a unit, as in \"100GB\"")
            }
            Self::Malformed(text, reason) => {
                write!(formatter, "{text:?} is not a size: {reason}")
            }
        }
    }
}

impl Error for ByteSizeParseError {}

impl TryFrom<String> for ConfiguredByteSize {
    type Error = ByteSizeParseError;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        let trimmed = text.trim();
        if !trimmed.ends_with(|character: char| character.is_ascii_alphabetic()) {
            return Err(ByteSizeParseError::MissingByteUnit(trimmed.to_owned()));
        }
        trimmed
            .parse::<ByteSize>()
            .map(Self)
            .map_err(|reason| ByteSizeParseError::Malformed(trimmed.to_owned(), reason))
    }
}

struct ByteUnit {
    symbol: &'static str,
    byte_count: u64,
}

impl From<ConfiguredByteSize> for String {
    fn from(configured: ConfiguredByteSize) -> Self {
        let total_bytes = configured.0.as_u64();
        let shortest_exact_unit = [
            ("TB", bytesize::TB),
            ("GB", bytesize::GB),
            ("MB", bytesize::MB),
            ("kB", bytesize::KB),
            ("TiB", bytesize::TIB),
            ("GiB", bytesize::GIB),
            ("MiB", bytesize::MIB),
            ("KiB", bytesize::KIB),
        ]
        .map(|(symbol, byte_count)| ByteUnit { symbol, byte_count })
        .into_iter()
        .filter(|unit| total_bytes > 0 && total_bytes.is_multiple_of(unit.byte_count))
        .min_by_key(|unit| total_bytes / unit.byte_count)
        .unwrap_or(ByteUnit {
            symbol: "B",
            byte_count: 1,
        });
        format!(
            "{}{}",
            total_bytes / shortest_exact_unit.byte_count,
            shortest_exact_unit.symbol
        )
    }
}

#[cfg(test)]
mod quantity_text_tests {
    use bytesize::ByteSize;

    use super::{ConfiguredByteSize, ConfiguredPower};

    #[test]
    fn byte_sizes_read_back_unchanged() {
        for written in ["100GB", "2GB", "1536MiB", "1GiB", "1500GB", "7B", "0B"] {
            let configured = ConfiguredByteSize::try_from(written.to_owned()).unwrap();
            assert_eq!(String::from(configured), written);
        }
    }

    #[test]
    fn decimal_and_binary_units_differ() {
        assert_eq!(
            ConfiguredByteSize::try_from("1 GB".to_owned()),
            Ok(ConfiguredByteSize::from(ByteSize::gb(1)))
        );
        assert_eq!(
            ConfiguredByteSize::try_from("1GiB".to_owned()),
            Ok(ConfiguredByteSize::from(ByteSize::gib(1)))
        );
    }

    #[test]
    fn sizes_without_a_unit_are_rejected() {
        assert!(
            ConfiguredByteSize::try_from("100".to_owned())
                .unwrap_err()
                .to_string()
                .contains("needs a unit")
        );
        assert!(ConfiguredByteSize::try_from("lotsGB".to_owned()).is_err());
    }

    #[test]
    fn powers_read_back_unchanged_and_need_watts() {
        for written in ["10W", "7.5W", "0W"] {
            let configured = written.parse::<ConfiguredPower>().unwrap();
            assert_eq!(String::from(configured), written);
        }
        for malformed in ["10", "W", "-3W", "10kg"] {
            assert!(malformed.parse::<ConfiguredPower>().is_err());
        }
    }
}
