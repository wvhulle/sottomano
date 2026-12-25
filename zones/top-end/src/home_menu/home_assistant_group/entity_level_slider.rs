use chrono::Locale;
use sottomano_panel_nodes::group_indicators::slider_control::{
    ControlMessage, SliderActivity, SliderControl, as_percent,
};
use sottomano_surfaces::glyph_icons::phosphor::Phosphor;
use sottomano_system_readings::home_assistant_entities::entity_controls::{
    EntityControl, EntityPower, LevelKind, LevelPower, LevelSetting,
};
use sottomano_toml_config::percentage::Percentage;

pub enum EntitySlider {
    Level(SliderControl),
    Levelless,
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

pub(super) fn adopt_percent_scroll_step(
    slider: &mut SliderControl,
    kind: LevelKind,
    scroll_step: Percentage,
) {
    match kind {
        LevelKind::LightBrightness
        | LevelKind::FanSpeed
        | LevelKind::CoverPosition
        | LevelKind::MediaVolume => slider.scroll_by(scroll_step),
        LevelKind::TargetTemperature | LevelKind::NumberValue => {}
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
    pub fn built(friendly_name: &str, glyph: Phosphor, control: &EntityControl) -> Self {
        let EntityControl::Level { setting, power } = control else {
            return EntitySlider::Levelless;
        };
        let slider = SliderControl::new(
            friendly_name.to_owned(),
            setting.lowest..=setting.highest,
            glyph,
        )
        .slider_step(setting.step)
        .scroll_step(setting.step)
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
        glyph: Phosphor,
        previous: &EntityControl,
        control: &EntityControl,
    ) -> Self {
        let EntityControl::Level { setting, power } = control else {
            return EntitySlider::Levelless;
        };
        match self {
            EntitySlider::Level(mut slider) if same_scale(previous, setting) => {
                slider.set_icon(glyph);
                slider.update(ControlMessage::Sample(setting.value));
                slider.update(ControlMessage::Activity(slider_activity(*power)));
                EntitySlider::Level(slider)
            }
            EntitySlider::Level(_) | EntitySlider::Levelless => {
                Self::built(friendly_name, glyph, control)
            }
        }
    }
}
