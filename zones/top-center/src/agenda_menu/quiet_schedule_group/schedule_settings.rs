use iced::Task;
use sottomano_panel_nodes::group_indicators::slider_control::{
    ControlMessage, SliderAction, SliderControl,
};

use super::{
    QuietScheduleMessage,
    clock_slider::{QuietSlider, clock_at, clock_minutes, screen_off_at, screen_off_position},
    quiet_schedule_control::QuietScheduleControl,
    quiet_window::QuietWindow,
    sqlite_quiet_hours,
    sqlite_quiet_hours::QuietHoursSchedule,
};

impl QuietScheduleControl {
    pub(super) fn schedule_at(&self, value_of: fn(&SliderControl) -> f32) -> QuietHoursSchedule {
        QuietHoursSchedule {
            schedule_adherence: self.schedule_adherence,
            start: clock_at(value_of(&self.sliders.quiet_from)),
            end: clock_at(value_of(&self.sliders.quiet_until)),
            screen_off: screen_off_at(value_of(&self.sliders.screen_off)),
        }
    }

    #[must_use]
    pub fn schedule(&self) -> QuietHoursSchedule {
        self.schedule_at(|slider| slider.expanding_slider.synced_value.reported_value)
    }

    pub(super) fn requested_schedule(&self) -> QuietHoursSchedule {
        self.schedule_at(|slider| slider.expanding_slider.synced_value.shown_value())
    }

    pub(super) fn adopt_schedule(&mut self, schedule: QuietHoursSchedule) {
        self.schedule_adherence = schedule.schedule_adherence;
        self.sliders
            .quiet_from
            .update(ControlMessage::SourceReported(clock_minutes(
                schedule.start,
            )));
        self.sliders
            .quiet_until
            .update(ControlMessage::SourceReported(clock_minutes(schedule.end)));
        self.sliders
            .screen_off
            .update(ControlMessage::SourceReported(screen_off_position(
                schedule.screen_off,
            )));
        self.sliders
            .screen_off
            .update(ControlMessage::Activity(schedule.screen_off.into()));
    }

    pub(super) fn window(&self) -> QuietWindow {
        let schedule = self.schedule();
        QuietWindow {
            start: schedule.start,
            end: schedule.end,
        }
    }

    pub(super) fn update_slider(
        &mut self,
        slider: QuietSlider,
        control: ControlMessage,
    ) -> Task<QuietScheduleMessage> {
        match self.sliders[slider].update(control) {
            SliderAction::Opened => {
                [QuietSlider::Start, QuietSlider::End, QuietSlider::ScreenOff]
                    .into_iter()
                    .filter(|other| *other != slider)
                    .for_each(|other| self.sliders[other].close());
                Task::none()
            }
            SliderAction::WriteLevel(value) => {
                if slider == QuietSlider::ScreenOff {
                    self.sliders
                        .screen_off
                        .update(ControlMessage::Activity(screen_off_at(value).into()));
                }
                Task::future(sqlite_quiet_hours::save(self.requested_schedule())).map(
                    move |store_outcome| QuietScheduleMessage::SliderChanged {
                        slider,
                        control: ControlMessage::persisted(value, store_outcome),
                    },
                )
            }
            SliderAction::None | SliderAction::SecondaryPressed => Task::none(),
        }
    }
}
