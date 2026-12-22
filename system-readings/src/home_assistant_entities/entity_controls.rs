use serde::{Deserialize, Deserializer};
use serde_json::{Map, Value};

use super::websocket_session::HomeAssistantFailure;

const FAN_SET_SPEED_FEATURE: u64 = 1;
const COVER_SET_POSITION_FEATURE: u64 = 4;
const BRIGHTNESS_FULL_SCALE: f64 = 255.0;
const PERCENT_FULL_SCALE: f64 = 100.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntityPower {
    On,
    Off,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LevelKind {
    LightBrightness,
    FanSpeed,
    CoverPosition,
    TargetTemperature,
    MediaVolume,
    NumberValue,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LevelPower {
    Toggles(EntityPower),
    Fixed,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LevelSetting {
    pub kind: LevelKind,
    pub value: f32,
    pub lowest: f32,
    pub highest: f32,
    pub step: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TriggerKind {
    Scene,
    Script,
    Button,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(from = "String")]
pub enum ReadingUnit {
    Measured(String),
    #[default]
    Unitless,
}

impl From<String> for ReadingUnit {
    fn from(unit: String) -> Self {
        ReadingUnit::Measured(unit)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum EntityControl {
    Switch(EntityPower),
    Level {
        setting: LevelSetting,
        power: LevelPower,
    },
    Trigger(TriggerKind),
    Reading(ReadingUnit),
    Unavailable,
}

#[must_use]
pub fn entity_domain(entity_id: &str) -> &str {
    entity_id
        .split_once('.')
        .map_or(entity_id, |(domain, _object_id)| domain)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
enum ColorMode {
    Onoff,
    #[serde(other)]
    Variable,
}

#[derive(Debug, Deserialize)]
struct UnitAttributes {
    #[serde(default)]
    unit_of_measurement: ReadingUnit,
}

#[derive(Debug, Deserialize)]
struct FeatureAttributes {
    #[serde(default)]
    supported_features: u64,
}

#[derive(Debug, Deserialize)]
struct LightAttributes {
    #[serde(default)]
    brightness: ReportedLevel,
    supported_color_modes: Vec<ColorMode>,
}

#[derive(Debug, Deserialize)]
struct FanSpeedAttributes {
    #[serde(default)]
    percentage: ReportedLevel,
    percentage_step: f64,
}

#[derive(Debug, Deserialize)]
struct CoverPositionAttributes {
    #[serde(default)]
    current_position: ReportedLevel,
}

#[derive(Debug, Deserialize)]
struct MediaPlayerAttributes {
    volume_level: Option<f64>,
}

#[derive(Debug, Deserialize)]
struct ClimateAttributes {
    temperature: Option<f64>,
    min_temp: f64,
    max_temp: f64,
    target_temp_step: Option<f64>,
}

#[derive(Debug, Deserialize)]
struct NumberAttributes {
    min: f64,
    max: f64,
    step: f64,
}

#[derive(Debug, Clone, Copy)]
struct BoundedValue {
    value: f64,
    lowest: f64,
    highest: f64,
    step: f64,
}

fn percent_level(kind: LevelKind, percent: f64, step: f64, power: EntityPower) -> EntityControl {
    EntityControl::Level {
        setting: LevelSetting {
            kind,
            value: percent as f32,
            lowest: 0.0,
            highest: PERCENT_FULL_SCALE as f32,
            step: step as f32,
        },
        power: LevelPower::Toggles(power),
    }
}

fn bounded_level(kind: LevelKind, bounded: BoundedValue) -> EntityControl {
    EntityControl::Level {
        setting: LevelSetting {
            kind,
            value: bounded.value as f32,
            lowest: bounded.lowest as f32,
            highest: bounded.highest as f32,
            step: bounded.step as f32,
        },
        power: LevelPower::Fixed,
    }
}

#[derive(Debug, Clone, Copy, Default)]
enum ReportedLevel {
    Reported(f64),
    #[default]
    Absent,
}

impl<'de> Deserialize<'de> for ReportedLevel {
    fn deserialize<LevelDeserializer: Deserializer<'de>>(
        deserializer: LevelDeserializer,
    ) -> Result<Self, LevelDeserializer::Error> {
        Ok(match Option::<f64>::deserialize(deserializer)? {
            Some(level) => ReportedLevel::Reported(level),
            None => ReportedLevel::Absent,
        })
    }
}

impl ReportedLevel {
    fn level_while(self, power: EntityPower, kind: LevelKind) -> Result<f64, HomeAssistantFailure> {
        match (self, power) {
            (ReportedLevel::Reported(level), _) => Ok(level),
            (ReportedLevel::Absent, EntityPower::Off) => Ok(0.0),
            (ReportedLevel::Absent, EntityPower::On) => {
                Err(HomeAssistantFailure::LevelMissing(kind))
            }
        }
    }
}

fn supported_features(attributes: &Map<String, Value>) -> Result<u64, HomeAssistantFailure> {
    Ok(FeatureAttributes::deserialize(attributes)?.supported_features)
}

fn light_control(
    attributes: &Map<String, Value>,
    power: EntityPower,
) -> Result<EntityControl, HomeAssistantFailure> {
    let light = LightAttributes::deserialize(attributes)?;
    if light
        .supported_color_modes
        .iter()
        .all(|color_mode| *color_mode == ColorMode::Onoff)
    {
        return Ok(EntityControl::Switch(power));
    }
    Ok(percent_level(
        LevelKind::LightBrightness,
        light
            .brightness
            .level_while(power, LevelKind::LightBrightness)?
            * PERCENT_FULL_SCALE
            / BRIGHTNESS_FULL_SCALE,
        1.0,
        power,
    ))
}

fn fan_control(
    attributes: &Map<String, Value>,
    power: EntityPower,
) -> Result<EntityControl, HomeAssistantFailure> {
    if supported_features(attributes)? & FAN_SET_SPEED_FEATURE == 0 {
        return Ok(EntityControl::Switch(power));
    }
    let fan = FanSpeedAttributes::deserialize(attributes)?;
    Ok(percent_level(
        LevelKind::FanSpeed,
        fan.percentage.level_while(power, LevelKind::FanSpeed)?,
        fan.percentage_step,
        power,
    ))
}

fn cover_control(
    attributes: &Map<String, Value>,
    power: EntityPower,
) -> Result<EntityControl, HomeAssistantFailure> {
    if supported_features(attributes)? & COVER_SET_POSITION_FEATURE == 0 {
        return Ok(EntityControl::Switch(power));
    }
    let cover = CoverPositionAttributes::deserialize(attributes)?;
    Ok(percent_level(
        LevelKind::CoverPosition,
        cover
            .current_position
            .level_while(power, LevelKind::CoverPosition)?,
        1.0,
        power,
    ))
}

fn media_player_control(
    attributes: &Map<String, Value>,
    power: EntityPower,
) -> Result<EntityControl, HomeAssistantFailure> {
    Ok(
        match MediaPlayerAttributes::deserialize(attributes)?.volume_level {
            Some(volume_level) => percent_level(
                LevelKind::MediaVolume,
                volume_level * PERCENT_FULL_SCALE,
                1.0,
                power,
            ),
            None => EntityControl::Switch(power),
        },
    )
}

fn climate_control(
    attributes: &Map<String, Value>,
    reading: EntityControl,
) -> Result<EntityControl, HomeAssistantFailure> {
    let climate = ClimateAttributes::deserialize(attributes)?;
    let Some(value) = climate.temperature else {
        return Ok(reading);
    };
    let Some(step) = climate.target_temp_step else {
        return Ok(reading);
    };
    Ok(bounded_level(
        LevelKind::TargetTemperature,
        BoundedValue {
            value,
            lowest: climate.min_temp,
            highest: climate.max_temp,
            step,
        },
    ))
}

fn number_control(
    state: &str,
    attributes: &Map<String, Value>,
    reading: EntityControl,
) -> Result<EntityControl, HomeAssistantFailure> {
    if state == "unknown" {
        return Ok(reading);
    }
    let value = state.parse::<f64>()?;
    let number = NumberAttributes::deserialize(attributes)?;
    Ok(bounded_level(
        LevelKind::NumberValue,
        BoundedValue {
            value,
            lowest: number.min,
            highest: number.max,
            step: number.step,
        },
    ))
}

impl EntityControl {
    pub fn decoded(
        entity_id: &str,
        state: &str,
        attributes: &Map<String, Value>,
    ) -> Result<Self, HomeAssistantFailure> {
        if state == "unavailable" {
            return Ok(EntityControl::Unavailable);
        }
        let power = match (entity_domain(entity_id), state) {
            ("cover", "closed") | ("media_player", "off" | "standby") | (_, "off") => {
                EntityPower::Off
            }
            ("cover" | "media_player", _) | (_, "on") => EntityPower::On,
            _ => EntityPower::Off,
        };
        let reading =
            EntityControl::Reading(UnitAttributes::deserialize(attributes)?.unit_of_measurement);
        match entity_domain(entity_id) {
            "light" => light_control(attributes, power),
            "fan" => fan_control(attributes, power),
            "cover" => cover_control(attributes, power),
            "media_player" => media_player_control(attributes, power),
            "climate" => climate_control(attributes, reading),
            "number" | "input_number" => number_control(state, attributes, reading),
            "switch" | "input_boolean" | "automation" | "siren" => Ok(EntityControl::Switch(power)),
            "scene" => Ok(EntityControl::Trigger(TriggerKind::Scene)),
            "script" => Ok(EntityControl::Trigger(TriggerKind::Script)),
            "button" | "input_button" => Ok(EntityControl::Trigger(TriggerKind::Button)),
            _ => Ok(reading),
        }
    }
}
