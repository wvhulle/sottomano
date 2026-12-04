use serde::{Deserialize, Serialize, Serializer};

#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq, Hash, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct SensorConfig {
    pub sensor: SensorChoice,
    pub warning_celsius: Threshold,
    pub critical_celsius: Threshold,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct ThresholdOverrides {
    pub warning: Threshold,
    pub critical: Threshold,
}

impl SensorConfig {
    #[must_use]
    pub fn overrides(&self) -> ThresholdOverrides {
        ThresholdOverrides {
            warning: self.warning_celsius,
            critical: self.critical_celsius,
        }
    }
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq, Hash)]
#[serde(from = "ChipSpec")]
pub enum SensorChoice {
    #[default]
    Automatic,
    Chip {
        chip: String,
        label: SensorLabel,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum SensorLabel {
    Any,
    Named(String),
}

#[derive(Debug, Clone, Copy, Default, Deserialize, PartialEq, Eq, Hash)]
#[serde(from = "u16")]
pub enum Threshold {
    #[default]
    FromHardware,
    Celsius(u16),
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct ChipSpec {
    chip: String,
    label: Option<String>,
}

impl From<ChipSpec> for SensorChoice {
    fn from(spec: ChipSpec) -> Self {
        SensorChoice::Chip {
            chip: spec.chip,
            label: spec.label.map_or(SensorLabel::Any, SensorLabel::Named),
        }
    }
}

impl From<u16> for Threshold {
    fn from(celsius: u16) -> Self {
        Threshold::Celsius(celsius)
    }
}

impl Serialize for Threshold {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Threshold::FromHardware => serializer.serialize_none(),
            Threshold::Celsius(celsius) => serializer.serialize_some(celsius),
        }
    }
}

impl Serialize for SensorChoice {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            SensorChoice::Automatic => serializer.serialize_none(),
            SensorChoice::Chip { chip, label } => serializer.serialize_some(&ChipSpec {
                chip: chip.clone(),
                label: match label {
                    SensorLabel::Any => None,
                    SensorLabel::Named(name) => Some(name.clone()),
                },
            }),
        }
    }
}
