use std::{
    error::Error,
    fmt,
    hash::{Hash, Hasher},
    num::ParseFloatError,
    str::FromStr,
};

use serde::{Deserialize, Serialize};
use uom::si::{f64::Ratio, ratio::percent};

#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Deserialize, Serialize)]
#[serde(try_from = "String", into = "String")]
pub struct Percentage(Ratio);

impl Eq for Percentage {}

impl Hash for Percentage {
    fn hash<State: Hasher>(&self, state: &mut State) {
        self.0.get::<percent>().to_bits().hash(state);
    }
}

impl Percentage {
    #[must_use]
    pub fn known(whole_percent: u32) -> Self {
        Self(Ratio::new::<percent>(f64::from(whole_percent)))
    }
}

impl From<Percentage> for Ratio {
    fn from(percentage: Percentage) -> Self {
        percentage.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PercentageParseError {
    MissingPercentSign(String),
    NotANumber(String, ParseFloatError),
    OutOfRange(String),
}

impl fmt::Display for PercentageParseError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingPercentSign(text) => write!(
                formatter,
                "{text:?} needs a percent sign: write it as \"{text}%\""
            ),
            Self::NotANumber(text, error) => write!(formatter, "{text:?} is not a number: {error}"),
            Self::OutOfRange(text) => {
                write!(formatter, "\"{text}%\" is not a percentage of zero or more")
            }
        }
    }
}

impl Error for PercentageParseError {}

impl FromStr for Percentage {
    type Err = PercentageParseError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let trimmed = text.trim();
        let number = trimmed
            .strip_suffix('%')
            .ok_or_else(|| PercentageParseError::MissingPercentSign(trimmed.to_owned()))?
            .trim();
        let percent_count = number
            .parse::<f64>()
            .map_err(|error| PercentageParseError::NotANumber(number.to_owned(), error))?;
        if percent_count.is_finite() && percent_count >= 0.0 {
            Ok(Self(Ratio::new::<percent>(percent_count.abs())))
        } else {
            Err(PercentageParseError::OutOfRange(number.to_owned()))
        }
    }
}

impl TryFrom<String> for Percentage {
    type Error = PercentageParseError;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        text.parse()
    }
}

impl fmt::Display for Percentage {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let two_decimals = (self.0.get::<percent>() * 100.0).round() / 100.0;
        write!(formatter, "{two_decimals}%")
    }
}

impl From<Percentage> for String {
    fn from(percentage: Percentage) -> Self {
        percentage.to_string()
    }
}

#[cfg(test)]
mod percentage_text_tests {
    use super::{Percentage, PercentageParseError};

    #[test]
    fn whole_percentages_read_back_unchanged() {
        for whole_percent in 0..=200 {
            let written = format!("{whole_percent}%");
            assert_eq!(written.parse::<Percentage>().unwrap().to_string(), written);
        }
    }

    #[test]
    fn spaces_and_decimals_are_read() {
        assert_eq!("20 %".parse(), Ok(Percentage::known(20)));
        assert_eq!("2.5%".parse::<Percentage>().unwrap().to_string(), "2.5%");
    }

    #[test]
    fn malformed_percentages_name_their_problem() {
        assert_eq!(
            "20".parse::<Percentage>().unwrap_err().to_string(),
            "\"20\" needs a percent sign: write it as \"20%\""
        );
        assert!(matches!(
            "many%".parse::<Percentage>(),
            Err(PercentageParseError::NotANumber(..))
        ));
        for out_of_range in ["-1%", "NaN%", "inf%"] {
            assert!(matches!(
                out_of_range.parse::<Percentage>(),
                Err(PercentageParseError::OutOfRange(_))
            ));
        }
    }
}
