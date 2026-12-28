use iced::{Subscription, Task};
use sottomano_panel_nodes::{
    group_indicators::node_tree::{
        ChildEvent, KeyedChildEvent, NodeAction, NodeOpening, NodeStateMessage,
    },
    menu_update::{ScreenOffOverride, ShellRequest},
};
use sottomano_surfaces::{
    background_runtime::{background_work::logged_failure_task, clock::Clock},
    menu_handles::menu_group_keys::AgendaGroupKey,
    node_paths::group_paths::GroupPath,
    notification_toasts::toast_messages::NotificationMessage,
};
use sottomano_system_readings::{
    desktop_notifications::quiet_requests::QuietStatus, login_session_presence::logind_manager,
    system_protocol_clients::dbus_desktop_buses::SystemBus,
};

use super::{
    QuietIndicatorMessage, QuietScheduleMessage,
    clock_slider::QuietSliders,
    quiet_phase_timing::{EdgeTimer, QuietControl},
    quiet_window::{QuietPhase, QuietScheduleAdherence},
    sqlite_quiet_hours::{self, QuietHoursSchedule, ScreenOffWhileQuiet},
};

pub struct QuietScheduleControl {
    pub schedule_adherence: QuietScheduleAdherence,
    pub sliders: QuietSliders,
    pub(super) control: QuietControl,
    pub phase: QuietPhase,
    pub published_status: QuietStatus,
    pub(super) edge_timer: EdgeTimer,
}

impl Default for QuietScheduleControl {
    fn default() -> Self {
        let defaults = QuietHoursSchedule::default();
        let mut quiet_schedule = Self {
            schedule_adherence: defaults.schedule_adherence,
            sliders: QuietSliders::default(),
            control: QuietControl::Scheduled,
            phase: QuietPhase::Inactive,
            published_status: QuietStatus::default(),
            edge_timer: EdgeTimer::Disarmed,
        };
        quiet_schedule.adopt_schedule(defaults);
        quiet_schedule
    }
}

impl QuietScheduleControl {
    pub fn load() -> Task<QuietScheduleMessage> {
        Task::perform(
            sqlite_quiet_hours::load(),
            QuietScheduleMessage::ScheduleLoaded,
        )
    }

    pub fn resume_subscription(system_bus: &SystemBus) -> Subscription<QuietScheduleMessage> {
        Subscription::run_with(system_bus.clone(), logind_manager::resumes)
            .map(|()| QuietScheduleMessage::EdgeDue)
    }

    fn toggle_schedule(&mut self) -> Task<QuietScheduleMessage> {
        self.schedule_adherence = self.schedule_adherence.toggled();
        self.control = QuietControl::Scheduled;
        logged_failure_task(
            "quiet hours schedule: save".to_owned(),
            sqlite_quiet_hours::save(self.requested_schedule()),
        )
    }

    fn close_sliders(&mut self) {
        self.sliders.quiet_from.close();
        self.sliders.quiet_until.close();
        self.sliders.screen_off.close();
    }

    fn handle(
        &mut self,
        message: QuietScheduleMessage,
        clock: Clock,
    ) -> NodeAction<QuietScheduleMessage> {
        match message {
            QuietScheduleMessage::ScheduleLoaded(schedule) => {
                self.adopt_schedule(schedule);
                NodeAction::None
            }
            QuietScheduleMessage::EdgeDue => {
                if self.manual_at(clock.local()).is_none() {
                    self.control = QuietControl::Scheduled;
                }
                NodeAction::None
            }
            QuietScheduleMessage::ToggleQuietNow => {
                self.toggle_quiet_now(clock.local());
                NodeAction::None
            }
            QuietScheduleMessage::Requested(request) => {
                self.follow_request(request, clock.local());
                NodeAction::None
            }
            QuietScheduleMessage::SliderChanged { slider, control } => {
                self.update_slider(slider, control).into()
            }
            QuietScheduleMessage::Indicator(KeyedChildEvent {
                event: ChildEvent::Node(QuietIndicatorMessage::FollowSchedulePressed),
                ..
            }) => self.toggle_schedule().into(),
            QuietScheduleMessage::Indicator(KeyedChildEvent {
                event: ChildEvent::Node(QuietIndicatorMessage::SliderChanged { slider, control }),
                ..
            }) => self.update_slider(slider, control).into(),
            QuietScheduleMessage::Indicator(KeyedChildEvent {
                event: ChildEvent::State(_),
                ..
            })
            | QuietScheduleMessage::State(_) => NodeAction::None,
        }
    }

    pub fn update(
        &mut self,
        message: QuietScheduleMessage,
        clock: Clock,
    ) -> NodeAction<QuietScheduleMessage> {
        let phase_before = self.phase;
        let screen_off_before = self.schedule().screen_off;
        let handled = self.handle(message, clock);
        let now = clock.local();
        self.phase = self.phase_at(now);
        let rearmed = self.rearm_edge(now);
        let screen_off = self.schedule().screen_off;
        let screen_off_override = match (self.phase, screen_off) {
            (QuietPhase::Active, ScreenOffWhileQuiet::After(timeout)) => {
                ScreenOffOverride::QuietHours(timeout)
            }
            (QuietPhase::Active, ScreenOffWhileQuiet::FollowsIdleTimer)
            | (QuietPhase::Inactive, _) => ScreenOffOverride::FollowsSlider,
        };
        let announcement = || {
            tracing::debug!(phase = ?self.phase, screen_off_override = ?screen_off_override, "quiet phase announced");
            NodeAction::Batch(vec![
                NodeAction::Shell(ShellRequest::Notification(
                    NotificationMessage::QuietPhaseChanged(self.phase),
                )),
                NodeAction::Shell(ShellRequest::ScreenOffOverride(screen_off_override)),
            ])
        };
        let announced = match (phase_before, self.phase) {
            (QuietPhase::Active, QuietPhase::Active) if screen_off != screen_off_before => {
                announcement()
            }
            (QuietPhase::Active, QuietPhase::Inactive)
            | (QuietPhase::Inactive, QuietPhase::Active) => announcement(),
            (QuietPhase::Active, QuietPhase::Active)
            | (QuietPhase::Inactive, QuietPhase::Inactive) => NodeAction::None,
        };
        let status = self.quiet_status(now);
        let status_report = if status == self.published_status {
            NodeAction::None
        } else {
            self.published_status = status;
            NodeAction::Shell(ShellRequest::QuietStatus(status))
        };
        NodeAction::Batch(vec![handled, rearmed.into(), announced, status_report])
    }

    pub fn shared_change(
        &mut self,
        message: &NodeStateMessage,
        clock: Clock,
    ) -> NodeAction<QuietScheduleMessage> {
        if let NodeStateMessage::Focus(focus) = message
            && focus
                .on_group(&GroupPath::Agenda(AgendaGroupKey::QuietSchedule))
                .group
                .opening()
                == NodeOpening::Closed
        {
            self.close_sliders();
        }
        self.update(QuietScheduleMessage::State(message.clone()), clock)
    }
}
