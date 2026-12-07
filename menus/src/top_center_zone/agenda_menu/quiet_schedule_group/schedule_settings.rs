use iced::Task;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    indicator_group_identity::{IndicatorGroupFamily, NodeName},
};
use sottomano_toml_config::Config;

use super::{
    QuietScheduleGroup, QuietScheduleMessage, QuietSlider,
    clock_slider::{
        ScheduleSlider, ScheduleSliderMessage, clock_at, clock_minutes, screen_off_at,
        screen_off_position,
    },
    quiet_window::QuietWindow,
    slider_message, sqlite_quiet_hours,
    sqlite_quiet_hours::QuietHoursSchedule,
};
use crate::group_indicators::{
    node_tree::{HoverCarded, NodeCard, NodePlace, PanelNode},
    slider_control::{Action, ControlMessage, SliderControl},
};

impl QuietScheduleGroup {
    pub(super) fn schedule_at(&self, value_of: fn(&SliderControl) -> f32) -> QuietHoursSchedule {
        QuietHoursSchedule {
            schedule_adherence: self.follow_schedule.schedule_adherence,
            start: clock_at(value_of(&self.quiet_from.slider)),
            end: clock_at(value_of(&self.quiet_until.slider)),
            screen_off: screen_off_at(value_of(&self.screen_off.slider)),
        }
    }

    #[must_use]
    pub fn schedule(&self) -> QuietHoursSchedule {
        self.schedule_at(|slider| slider.expanding_slider.synced_value.reported_value())
    }

    pub(super) fn requested_schedule(&self) -> QuietHoursSchedule {
        self.schedule_at(|slider| slider.expanding_slider.synced_value.shown_value())
    }

    pub(super) fn adopt_schedule(&mut self, schedule: QuietHoursSchedule) {
        self.follow_schedule.schedule_adherence = schedule.schedule_adherence;
        self.quiet_from
            .slider
            .update(ControlMessage::Sample(clock_minutes(schedule.start)));
        self.quiet_until
            .slider
            .update(ControlMessage::Sample(clock_minutes(schedule.end)));
        self.screen_off
            .slider
            .update(ControlMessage::Sample(screen_off_position(
                schedule.screen_off,
            )));
        self.screen_off
            .slider
            .update(ControlMessage::Activity(schedule.screen_off.into()));
    }

    pub(super) fn window(&self) -> QuietWindow {
        let schedule = self.schedule();
        QuietWindow {
            start: schedule.start,
            end: schedule.end,
        }
    }

    pub(super) fn slider_row(&self, slider: QuietSlider) -> &ScheduleSlider {
        match slider {
            QuietSlider::Start => &self.quiet_from,
            QuietSlider::End => &self.quiet_until,
            QuietSlider::ScreenOff => &self.screen_off,
        }
    }

    pub(super) fn slider_row_mut(&mut self, slider: QuietSlider) -> &mut ScheduleSlider {
        match slider {
            QuietSlider::Start => &mut self.quiet_from,
            QuietSlider::End => &mut self.quiet_until,
            QuietSlider::ScreenOff => &mut self.screen_off,
        }
    }

    pub(super) fn update_slider(
        &mut self,
        slider: QuietSlider,
        control: ControlMessage,
    ) -> Task<QuietScheduleMessage> {
        match self.slider_row_mut(slider).slider.update(control) {
            Action::Opened => {
                [QuietSlider::Start, QuietSlider::End, QuietSlider::ScreenOff]
                    .into_iter()
                    .filter(|other| *other != slider)
                    .for_each(|other| self.slider_row_mut(other).slider.close());
                Task::none()
            }
            Action::Commit(value) => {
                if slider == QuietSlider::ScreenOff {
                    self.screen_off
                        .slider
                        .update(ControlMessage::Activity(screen_off_at(value).into()));
                }
                let delivered = slider_message(slider);
                Task::future(sqlite_quiet_hours::save(self.requested_schedule())).map(
                    move |store_outcome| {
                        delivered(ScheduleSliderMessage::Control(ControlMessage::persisted(
                            value,
                            store_outcome,
                        )))
                    },
                )
            }
            Action::None | Action::Right | Action::Adjust(_) => Task::none(),
        }
    }
}

impl HoverCarded for QuietScheduleGroup {
    type CardInput<'input> = &'input NodeName;

    fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::QuietSchedule.title())
    }

    fn card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        row: &'node NodeName,
    ) -> NodeCard {
        match row {
            name if *name == self.follow_schedule.name() => NodeCard::described(
                Vec::new(),
                &self.follow_schedule.gestures(config, NodePlace::PanelItem),
            ),
            name => match [QuietSlider::Start, QuietSlider::End, QuietSlider::ScreenOff]
                .into_iter()
                .map(|slider| self.slider_row(slider))
                .find(|slider_row| slider_row.name() == *name)
            {
                Some(slider_row) => NodeCard::described(
                    slider_row.slider.readout_hover_card(),
                    &slider_row.gestures(config, NodePlace::PanelItem),
                ),
                None => NodeCard::default(),
            },
        }
    }
}
