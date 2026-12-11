use chrono::Locale;
use sottomano_panel_nodes::group_indicators::slider_control::{
    ControlMessage, SliderActivity, SliderControl, as_percent,
};
use sottomano_surfaces::glyph_icons::phosphor::{Phosphor, Weight};
use sottomano_system_readings::home_assistant_entities::entity_controls::{
    EntityControl, EntityPower, LevelKind, LevelPower, LevelSetting,
};

const PERCENT_SCROLL_STEP: f32 = 5.0;

pub enum EntitySlider {
    Level(SliderControl),
    Levelless,
}

pub fn level_glyph(kind: LevelKind) -> Phosphor {
    match kind {
        LevelKind::LightBrightness => Phosphor::Lightbulb(Weight::Regular),
        LevelKind::FanSpeed => Phosphor::Fan(Weight::Regular),
        LevelKind::CoverPosition => Phosphor::Door(Weight::Regular),
        LevelKind::TargetTemperature => Phosphor::Thermometer(Weight::Regular),
        LevelKind::MediaVolume => Phosphor::SpeakerHigh(Weight::Regular),
        LevelKind::NumberValue => Phosphor::Hash(Weight::Regular),
    }
}

fn level_readout(kind: LevelKind) -> fn(f32, Locale) -> String {
    match kind {
        LevelKind::LightBrightness
        | LevelKind::FanSpeed
        | LevelKind::CoverPosition
        | LevelKind::MediaVolume => |value, _| format!("{}%", as_percent(value)),
        LevelKind::TargetTemperature => |value, _| format!("{value:.1}°"),
        LevelKind::NumberValue => |value, _| format!("{value}"),
    }
}

fn power_hint(kind: LevelKind) -> &'static str {
    match kind {
        LevelKind::CoverPosition => "open or close",
        LevelKind::LightBrightness
        | LevelKind::FanSpeed
        | LevelKind::MediaVolume
        | LevelKind::TargetTemperature
        | LevelKind::NumberValue => "turn on or off",
    }
}

fn scroll_step(setting: &LevelSetting) -> f32 {
    match setting.kind {
        LevelKind::LightBrightness
        | LevelKind::FanSpeed
        | LevelKind::CoverPosition
        | LevelKind::MediaVolume => PERCENT_SCROLL_STEP,
        LevelKind::TargetTemperature | LevelKind::NumberValue => setting.step,
    }
}

fn slider_activity(power: LevelPower) -> SliderActivity {
    match power {
        LevelPower::Toggles(EntityPower::Off) => SliderActivity::Inactive,
        LevelPower::Toggles(EntityPower::On) | LevelPower::Fixed => SliderActivity::Active,
    }
}

fn same_scale(previous: &EntityControl, setting: &LevelSetting) -> bool {
    let EntityControl::Level {
        setting: previous_setting,
        ..
    } = previous
    else {
        return false;
    };
    previous_setting.kind == setting.kind
        && previous_setting.lowest.to_bits() == setting.lowest.to_bits()
        && previous_setting.highest.to_bits() == setting.highest.to_bits()
        && previous_setting.step.to_bits() == setting.step.to_bits()
}

impl EntitySlider {
    #[must_use]
    pub fn built(friendly_name: &str, control: &EntityControl) -> Self {
        let EntityControl::Level { setting, power } = control else {
            return EntitySlider::Levelless;
        };
        let slider = SliderControl::new(
            friendly_name.to_owned(),
            setting.lowest..=setting.highest,
            level_glyph(setting.kind),
        )
        .slider_step(setting.step)
        .scroll_step(scroll_step(setting))
        .readout(level_readout(setting.kind));
        let mut slider = match power {
            LevelPower::Toggles(_) => slider.right_click(power_hint(setting.kind)),
            LevelPower::Fixed => slider,
        };
        slider.update(ControlMessage::Sample(setting.value));
        slider.update(ControlMessage::Activity(slider_activity(*power)));
        EntitySlider::Level(slider)
    }

    #[must_use]
    pub fn followed(
        self,
        friendly_name: &str,
        previous: &EntityControl,
        control: &EntityControl,
    ) -> Self {
        let EntityControl::Level { setting, power } = control else {
            return EntitySlider::Levelless;
        };
        match self {
            EntitySlider::Level(mut slider) if same_scale(previous, setting) => {
                slider.update(ControlMessage::Sample(setting.value));
                slider.update(ControlMessage::Activity(slider_activity(*power)));
                EntitySlider::Level(slider)
            }
            EntitySlider::Level(_) | EntitySlider::Levelless => Self::built(friendly_name, control),
        }
    }
}
