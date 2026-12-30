use iced::{Subscription, Task};
use sottomano_panel_nodes::{
    group_indicators::{
        node_tree::{ChildEvent, KeyedChildEvent, NodeAction, NodeOpening, NodeStateMessage},
        slider_control::ControlMessage,
        toggle_control::ToggleMessage,
    },
    menu_update::ShellRequest,
};
use sottomano_surfaces::{
    background_runtime::{
        background_work::{logged_failure_task, source_subscription},
        clock::Clock,
    },
    menu_handles::menu_group_keys::DisplayGroupKey,
    node_paths::group_paths::GroupPath,
};
use sottomano_system_readings::{
    desktop_notifications::appearance_requests::AppearanceStatus,
    login_session_presence::logind_manager,
    screen_brightness_color::{solar_switch_schedule::ColorMode, umbra_dark_mode::DarkModeSource},
    system_protocol_clients::dbus_desktop_buses::SystemBus,
};

use super::{
    DarkModeIndicatorMessage, DarkModeMessage, SwitchDecision,
    dark_mode_readings::DarkModeReadings, offset_slider::time_delta_to_minutes,
    scheduled_switch_timer::SwitchTimer, sqlite_dark_mode_schedule,
};

pub struct DarkModeControl {
    pub readings: DarkModeReadings,
    pub(super) switch_timer: SwitchTimer,
    pub published_status: AppearanceStatus,
}

impl From<Clock> for DarkModeControl {
    fn from(clock: Clock) -> Self {
        Self {
            readings: DarkModeReadings::from(clock),
            switch_timer: SwitchTimer::Unarmed,
            published_status: AppearanceStatus::default(),
        }
    }
}

impl DarkModeControl {
    pub fn load() -> Task<DarkModeMessage> {
        Task::perform(
            sqlite_dark_mode_schedule::load(),
            DarkModeMessage::ScheduleLoaded,
        )
    }

    pub fn resume_subscription(system_bus: &SystemBus) -> Subscription<DarkModeMessage> {
        Subscription::run_with(system_bus.clone(), logind_manager::resumes)
            .map(|()| DarkModeMessage::SwitchDue)
    }

    #[must_use]
    pub fn scheme(&self) -> ColorMode {
        self.readings
            .color_mode
            .sample
            .get()
            .map_or(ColorMode::Dark, |dark_mode| dark_mode.color_mode)
    }

    fn indicator_pressed(
        &mut self,
        event: ChildEvent<DarkModeIndicatorMessage>,
    ) -> NodeAction<DarkModeMessage> {
        match event {
            ChildEvent::Node(DarkModeIndicatorMessage::ColorModePressed) => self
                .readings
                .color_mode
                .press(&DarkModeSource)
                .map(DarkModeMessage::ColorMode)
                .into(),
            ChildEvent::Node(DarkModeIndicatorMessage::AutoSwitchPressed) => {
                self.readings.auto_switch.toggle_auto_switch();
                logged_failure_task(
                    "dark mode schedule: save".to_owned(),
                    sqlite_dark_mode_schedule::save(self.readings.auto_switch.saved_schedule),
                )
                .into()
            }
            ChildEvent::Node(DarkModeIndicatorMessage::OffsetControlled { edge, control }) => {
                self.update_offset_slider(edge, control).into()
            }
            ChildEvent::State(_) => NodeAction::None,
        }
    }

    fn handle(&mut self, message: DarkModeMessage, clock: Clock) -> NodeAction<DarkModeMessage> {
        match message {
            DarkModeMessage::ScheduleLoaded(saved) => {
                self.readings.auto_switch.saved_schedule = saved;
                [ColorMode::Light, ColorMode::Dark]
                    .into_iter()
                    .for_each(|edge| {
                        let minutes =
                            time_delta_to_minutes(saved.sun_event_offsets.offset_for_mode(edge));
                        self.readings.offsets[edge].update(ControlMessage::SourceReported(minutes));
                    });
                NodeAction::None
            }
            DarkModeMessage::LocationFix(delivery) => {
                if let Ok(location) = delivery {
                    self.readings
                        .auto_switch
                        .update_location(location.fix.position);
                }
                NodeAction::None
            }
            DarkModeMessage::SwitchDue => {
                let now = clock.utc();
                let decision = self.readings.auto_switch.switch_decision_at(now);
                self.readings.auto_switch.mark_checked(now);
                match decision {
                    SwitchDecision::Apply(mode) => self.apply_color_mode(mode).into(),
                    SwitchDecision::Hold => NodeAction::None,
                }
            }
            DarkModeMessage::Requested(request) => self.follow_appearance_request(request, clock),
            DarkModeMessage::ColorMode(message) => self
                .readings
                .color_mode
                .update(message, clock)
                .map(DarkModeMessage::ColorMode)
                .into(),
            DarkModeMessage::OffsetControlled { edge, control } => {
                self.update_offset_slider(edge, control).into()
            }
            DarkModeMessage::Indicator(KeyedChildEvent { event, .. }) => {
                self.indicator_pressed(event)
            }
            DarkModeMessage::State(_) => NodeAction::None,
        }
    }

    pub fn update(
        &mut self,
        message: DarkModeMessage,
        clock: Clock,
    ) -> NodeAction<DarkModeMessage> {
        let handled = self.handle(message, clock);
        NodeAction::Batch(vec![handled, self.settled(clock)])
    }

    pub fn shared_change(
        &mut self,
        message: &NodeStateMessage,
        clock: Clock,
    ) -> NodeAction<DarkModeMessage> {
        if let NodeStateMessage::Focus(focus) = message
            && focus
                .on_group(&GroupPath::from(DisplayGroupKey::DarkMode))
                .group
                .opening()
                == NodeOpening::Closed
        {
            self.close_sliders();
        }
        self.settled(clock)
    }

    fn settled(&mut self, clock: Clock) -> NodeAction<DarkModeMessage> {
        let status = self.appearance_status(clock);
        let status_report = if status == self.published_status {
            NodeAction::None
        } else {
            self.published_status = status;
            NodeAction::Shell(ShellRequest::AppearanceStatus(status))
        };
        NodeAction::Batch(vec![self.rearm_switch(clock).into(), status_report])
    }

    fn close_sliders(&mut self) {
        self.readings.offsets.sunrise.close();
        self.readings.offsets.sunset.close();
    }

    pub fn subscription() -> Subscription<DarkModeMessage> {
        source_subscription(DarkModeSource)
            .map(|delivery| DarkModeMessage::ColorMode(ToggleMessage::Sample(delivery)))
    }
}
