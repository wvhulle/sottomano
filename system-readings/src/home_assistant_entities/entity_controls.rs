use serde_json::{Map, Value};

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

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReadingUnit {
    Measured(String),
    Unitless,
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

fn numeric_attribute(attributes: &Map<String, Value>, attribute_name: &str) -> Option<f64> {
    attributes.get(attribute_name).and_then(Value::as_f64)
}

fn feature_supported(attributes: &Map<String, Value>, feature_bit: u64) -> bool {
    attributes
        .get("supported_features")
        .and_then(Value::as_u64)
        .is_some_and(|supported_features| supported_features & feature_bit != 0)
}

fn dimmable_light(attributes: &Map<String, Value>) -> bool {
    attributes
        .get("supported_color_modes")
        .and_then(Value::as_array)
        .is_some_and(|color_modes| {
            color_modes
                .iter()
                .filter_map(Value::as_str)
                .any(|color_mode| color_mode != "onoff")
        })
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

fn bounded_level(
    kind: LevelKind,
    value: f64,
    attributes: &Map<String, Value>,
    [lowest_name, highest_name, step_name]: [&str; 3],
) -> EntityControl {
    let Some(lowest) = numeric_attribute(attributes, lowest_name) else {
        return EntityControl::Reading(reading_unit(attributes));
    };
    let Some(highest) = numeric_attribute(attributes, highest_name) else {
        return EntityControl::Reading(reading_unit(attributes));
    };
    let Some(step) = numeric_attribute(attributes, step_name) else {
        return EntityControl::Reading(reading_unit(attributes));
    };
    EntityControl::Level {
        setting: LevelSetting {
            kind,
            value: value as f32,
            lowest: lowest as f32,
            highest: highest as f32,
            step: step as f32,
        },
        power: LevelPower::Fixed,
    }
}

fn reading_unit(attributes: &Map<String, Value>) -> ReadingUnit {
    match attributes
        .get("unit_of_measurement")
        .and_then(Value::as_str)
    {
        Some(unit) => ReadingUnit::Measured(unit.to_owned()),
        None => ReadingUnit::Unitless,
    }
}

impl EntityControl {
    #[must_use]
    pub fn decoded(entity_id: &str, state: &str, attributes: &Map<String, Value>) -> Self {
        if state == "unavailable" {
            return EntityControl::Unavailable;
        }
        let power = match (entity_domain(entity_id), state) {
            ("cover", "closed") | ("media_player", "off" | "standby") | (_, "off") => {
                EntityPower::Off
            }
            ("cover" | "media_player", _) | (_, "on") => EntityPower::On,
            _ => EntityPower::Off,
        };
        match entity_domain(entity_id) {
            "light" if dimmable_light(attributes) => percent_level(
                LevelKind::LightBrightness,
                numeric_attribute(attributes, "brightness").unwrap_or(0.0) * PERCENT_FULL_SCALE
                    / BRIGHTNESS_FULL_SCALE,
                1.0,
                power,
            ),
            "fan" if feature_supported(attributes, FAN_SET_SPEED_FEATURE) => percent_level(
                LevelKind::FanSpeed,
                numeric_attribute(attributes, "percentage").unwrap_or(0.0),
                numeric_attribute(attributes, "percentage_step").unwrap_or(1.0),
                power,
            ),
            "cover" if feature_supported(attributes, COVER_SET_POSITION_FEATURE) => percent_level(
                LevelKind::CoverPosition,
                numeric_attribute(attributes, "current_position").unwrap_or(0.0),
                1.0,
                power,
            ),
            "media_player" if attributes.contains_key("volume_level") => percent_level(
                LevelKind::MediaVolume,
                numeric_attribute(attributes, "volume_level").unwrap_or(0.0) * PERCENT_FULL_SCALE,
                1.0,
                power,
            ),
            "climate" => match numeric_attribute(attributes, "temperature") {
                Some(target_temperature) => bounded_level(
                    LevelKind::TargetTemperature,
                    target_temperature,
                    attributes,
                    ["min_temp", "max_temp", "target_temp_step"],
                ),
                None => EntityControl::Reading(reading_unit(attributes)),
            },
            "number" | "input_number" => match state.parse::<f64>() {
                Ok(number_value) => bounded_level(
                    LevelKind::NumberValue,
                    number_value,
                    attributes,
                    ["min", "max", "step"],
                ),
                Err(_) => EntityControl::Reading(reading_unit(attributes)),
            },
            "light" | "fan" | "cover" | "media_player" | "switch" | "input_boolean"
            | "automation" | "siren" => EntityControl::Switch(power),
            "scene" => EntityControl::Trigger(TriggerKind::Scene),
            "script" => EntityControl::Trigger(TriggerKind::Script),
            "button" | "input_button" => EntityControl::Trigger(TriggerKind::Button),
            _ => EntityControl::Reading(reading_unit(attributes)),
        }
    }
}
