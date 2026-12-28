use sottomano_panel_nodes::group_indicators::{node_tree::Presence, toggle_control::ToggleControl};
use sottomano_surfaces::background_runtime::clock::Clock;
use sottomano_system_readings::screen_brightness_color::umbra_dark_mode::DarkModeSource;

use super::{auto_switch_schedule::AutoSwitchToggle, offset_slider::OffsetSliders};

pub struct DarkModeReadings {
    pub color_mode: ToggleControl<DarkModeSource>,
    pub auto_switch: AutoSwitchToggle,
    pub offsets: OffsetSliders,
}

#[derive(Clone, Copy)]
pub struct DarkModeInput<'parent> {
    pub readings: &'parent DarkModeReadings,
}

impl From<Clock> for DarkModeReadings {
    fn from(clock: Clock) -> Self {
        Self {
            color_mode: ToggleControl::default(),
            auto_switch: AutoSwitchToggle::new(clock),
            offsets: OffsetSliders::default(),
        }
    }
}

impl DarkModeReadings {
    #[must_use]
    pub fn schedule_presence(&self) -> Presence {
        match self.color_mode.sample.get() {
            Some(_) => Presence::Listed,
            None => Presence::Unlisted,
        }
    }
}
