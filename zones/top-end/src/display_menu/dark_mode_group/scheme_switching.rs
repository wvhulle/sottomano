use iced::Task;
use sottomano_panel_nodes::group_indicators::slider_control::{ControlMessage, SliderAction};
use sottomano_surfaces::hover_cards::latest_source_value::CommandOutcome;
use sottomano_system_commands::screen_brightness_color::umbra_mode_writes::set_mode;
use sottomano_system_readings::{
    blocking_background_work::blocking,
    screen_brightness_color::{solar_switch_schedule::ColorMode, umbra_dark_mode::DarkMode},
};

use super::{
    DarkModeMessage, dark_mode_control::DarkModeControl, offset_slider::minutes_to_time_delta,
    sqlite_dark_mode_schedule,
};

impl DarkModeControl {
    pub(super) fn update_offset_slider(
        &mut self,
        edge: ColorMode,
        control_message: ControlMessage,
    ) -> Task<DarkModeMessage> {
        match self.readings.offsets[edge].update(control_message) {
            SliderAction::Opened => {
                self.readings.offsets[edge.opposite_mode()].close();
                Task::none()
            }
            SliderAction::WriteLevel(value) => {
                let schedule = &mut self.readings.auto_switch;
                let offsets = schedule
                    .saved_schedule
                    .sun_event_offsets
                    .with_offset_for_mode(edge, minutes_to_time_delta(value));
                schedule.change_sun_event_offsets(offsets);
                Task::future(sqlite_dark_mode_schedule::save(schedule.saved_schedule)).map(
                    move |store_outcome| DarkModeMessage::OffsetControlled {
                        edge,
                        control: ControlMessage::persisted(value, store_outcome),
                    },
                )
            }
            SliderAction::None | SliderAction::SecondaryPressed => Task::none(),
        }
    }

    pub(super) fn apply_color_mode(&mut self, mode: ColorMode) -> Task<DarkModeMessage> {
        self.readings
            .color_mode
            .sample
            .apply_command(CommandOutcome::Applied {
                expected_value: DarkMode { color_mode: mode },
            });
        Task::future(blocking("umbra set", move || {
            if let Err(umbra_failure) = set_mode(mode) {
                tracing::warn!(mode = mode.umbra_name(), error = %umbra_failure, "umbra set failed");
            }
        }))
        .discard()
    }
}
