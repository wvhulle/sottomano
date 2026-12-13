use std::sync::Arc;

use iced::Task;
use sottomano_panel_nodes::group_indicators::slider_control::{Action, ControlMessage};
use sottomano_surfaces::hover_cards::latest_source_value::CommandOutcome;
use sottomano_system_commands::screen_brightness_color::umbra_mode_writes::set_mode;
use sottomano_system_readings::{
    blocking_background_work::blocking,
    screen_brightness_color::{solar_switch_schedule::ColorMode, umbra_dark_mode::DarkMode},
};

use super::{
    DarkModeGroup, DarkModeMessage,
    offset_slider::{OffsetSlider, OffsetSliderMessage, minutes_to_time_delta},
    sqlite_dark_mode_schedule,
};

impl DarkModeGroup {
    pub(super) fn offset_slider_mut(&mut self, edge: ColorMode) -> &mut OffsetSlider {
        match edge {
            ColorMode::Light => &mut self.sunrise_offset,
            ColorMode::Dark => &mut self.sunset_offset,
        }
    }

    pub(super) fn update_offset_slider(
        &mut self,
        edge: ColorMode,
        control_message: ControlMessage,
    ) -> Task<DarkModeMessage> {
        match self.offset_slider_mut(edge).slider.update(control_message) {
            Action::Opened => {
                self.offset_slider_mut(edge.opposite_mode()).slider.close();
                Task::none()
            }
            Action::Commit(value) => {
                let schedule = &mut self.auto_switch.schedule;
                let offsets = schedule
                    .saved_schedule
                    .sun_event_offsets
                    .with_offset_for_mode(edge, minutes_to_time_delta(value));
                schedule.change_sun_event_offsets(offsets);
                let delivered: fn(OffsetSliderMessage) -> DarkModeMessage = match edge {
                    ColorMode::Light => DarkModeMessage::SunriseOffset,
                    ColorMode::Dark => DarkModeMessage::SunsetOffset,
                };
                Task::future(sqlite_dark_mode_schedule::save(schedule.saved_schedule)).map(
                    move |store_outcome| {
                        delivered(OffsetSliderMessage::Control(ControlMessage::persisted(
                            value,
                            store_outcome,
                        )))
                    },
                )
            }
            Action::None | Action::Right | Action::Adjust(_) => Task::none(),
        }
    }

    pub(super) fn apply_color_mode(&mut self, mode: ColorMode) -> Task<DarkModeMessage> {
        self.color_mode
            .mode_toggle
            .apply_command(CommandOutcome::Applied {
                expected_value: Arc::new(DarkMode { color_mode: mode }),
            });
        Task::future(blocking("umbra set", move || {
            if let Err(umbra_failure) = set_mode(mode) {
                tracing::warn!(mode = mode.umbra_name(), error = %umbra_failure, "umbra set failed");
            }
        }))
        .discard()
    }
}
