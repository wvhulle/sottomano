use sottomano_system_readings::system_protocol_clients::dbus_desktop_buses::SystemBus;

mod clock_slider;
mod follow_schedule;
mod quiet_phase_timing;
#[cfg(test)]
mod quiet_request_tests;
mod quiet_schedule_rows;
pub mod quiet_window;
mod schedule_settings;
mod sqlite_quiet_hours;

use std::ops::RangeInclusive;

use corredo::{
    popovers::{MenuItem, MenuRow, MenuRowContent, MenuRowEmphasis, MenuRowLayout},
    theming::text_color,
};
use iced::{Alignment, Element, Subscription, Task, widget::row};
use sottomano_panel_nodes::{
    group_indicators::{
        node_tree::{
            DrawPlacement, GroupState, IndicatorState, NodeAction, NodeOpening, NodeStateMessage,
            PanelItem, PanelNode, PinState,
        },
        slider_control::SliderControl,
    },
    idle_chain::idle_notify_ladder::{IdleTimeout, MAX_POSITION, timeout_at},
    menu_update::{ScreenOffOverride, ShellRequest},
};
use sottomano_surfaces::{
    background_runtime::{background_work::logged_failure_task, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
        weather_icons::WeatherIcon,
    },
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    localized_text::localized_durations::duration_text,
    notification_toasts::toast_messages::NotificationMessage,
    shell_theme::menu_row_metrics::menu_metrics,
};
use sottomano_system_readings::{
    desktop_notifications::quiet_requests::{QuietRequest, QuietStatus},
    login_session_presence::logind_manager,
    system_protocol_clients::dbus_desktop_buses::DesktopBuses,
};
use sottomano_toml_config::Config;

use self::{
    clock_slider::{ScheduleSlider, ScheduleSliderMessage, new_clock_slider},
    follow_schedule::{FOLLOW_SCHEDULE_NAME, FollowSchedule, FollowScheduleMessage},
    quiet_phase_timing::{EdgeTimer, QuietControl},
    quiet_window::QuietPhase,
    sqlite_quiet_hours::{QuietHoursSchedule, ScreenOffWhileQuiet},
};

const MINUTES_PER_DAY: f32 = 24.0 * 60.0;
const CLOCK_STEP_MINUTES: f32 = 15.0;
const CLOCK_MINUTES: RangeInclusive<f32> = 0.0..=(MINUTES_PER_DAY - CLOCK_STEP_MINUTES);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuietSlider {
    Start,
    End,
    ScreenOff,
}

#[derive(Debug, Clone)]
pub enum QuietScheduleMessage {
    ScheduleLoaded(QuietHoursSchedule),
    EdgeDue,
    ToggleQuietNow,
    Requested(QuietRequest),
    FollowSchedule(FollowScheduleMessage),
    QuietFrom(ScheduleSliderMessage),
    QuietUntil(ScheduleSliderMessage),
    ScreenOff(ScheduleSliderMessage),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for QuietScheduleMessage {
    fn from(message: NodeStateMessage) -> Self {
        QuietScheduleMessage::State(message)
    }
}

fn slider_message(slider: QuietSlider) -> fn(ScheduleSliderMessage) -> QuietScheduleMessage {
    match slider {
        QuietSlider::Start => QuietScheduleMessage::QuietFrom,
        QuietSlider::End => QuietScheduleMessage::QuietUntil,
        QuietSlider::ScreenOff => QuietScheduleMessage::ScreenOff,
    }
}

pub struct QuietScheduleGroup {
    pub follow_schedule: FollowSchedule,
    pub quiet_from: ScheduleSlider,
    pub quiet_until: ScheduleSlider,
    pub screen_off: ScheduleSlider,
    control: QuietControl,
    pub phase: QuietPhase,
    pub published_status: QuietStatus,
    edge_timer: EdgeTimer,
    pub state: GroupState,
}

impl Default for QuietScheduleGroup {
    fn default() -> Self {
        let defaults = QuietHoursSchedule::default();
        let state = GroupState::from(IndicatorGroupIdentity::sole(
            IndicatorGroupFamily::QuietSchedule,
        ));
        let slider_row = |slider: SliderControl| ScheduleSlider {
            state: IndicatorState::from(state.row_key(&NodeName::Named(slider.name.clone()))),
            slider,
        };
        let mut quiet_schedule_group = Self {
            follow_schedule: FollowSchedule {
                schedule_adherence: defaults.schedule_adherence,
                state: IndicatorState::from(state.row_key(&NodeName::fixed(FOLLOW_SCHEDULE_NAME))),
            },
            quiet_from: slider_row(new_clock_slider("Quiet from", WeatherIcon::Sunset)),
            quiet_until: slider_row(new_clock_slider("Quiet until", WeatherIcon::Sunrise)),
            screen_off: slider_row(
                SliderControl::new(
                    "Screen off while quiet",
                    0.0..=MAX_POSITION,
                    Phosphor::Monitor(Weight::Regular),
                )
                .readout(|value, locale| match timeout_at(value) {
                    IdleTimeout::After(offset) => format!("+{}", duration_text(offset, locale)),
                    IdleTimeout::Never => "∞".to_owned(),
                })
                .label(|value, locale| match timeout_at(value) {
                    IdleTimeout::After(offset) => {
                        Some(format!("+{}", duration_text(offset, locale)))
                    }
                    IdleTimeout::Never => None,
                }),
            ),
            control: QuietControl::Scheduled,
            phase: QuietPhase::Inactive,
            published_status: QuietStatus::default(),
            edge_timer: EdgeTimer::Disarmed,
            state,
        };
        quiet_schedule_group.adopt_schedule(defaults);
        quiet_schedule_group
    }
}

impl QuietScheduleGroup {
    pub fn load() -> Task<QuietScheduleMessage> {
        Task::perform(
            sqlite_quiet_hours::load(),
            QuietScheduleMessage::ScheduleLoaded,
        )
    }

    pub fn resume_subscription(buses: &DesktopBuses) -> Subscription<QuietScheduleMessage> {
        Subscription::run_with(SystemBus::from(buses), logind_manager::resumes)
            .map(|()| QuietScheduleMessage::EdgeDue)
    }

    fn handle(
        &mut self,
        message: QuietScheduleMessage,
        config: &Config,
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
            QuietScheduleMessage::FollowSchedule(FollowScheduleMessage::Pressed) => {
                self.follow_schedule.schedule_adherence =
                    self.follow_schedule.schedule_adherence.toggled();
                self.control = QuietControl::Scheduled;
                logged_failure_task(
                    "quiet hours schedule: save".to_owned(),
                    sqlite_quiet_hours::save(self.requested_schedule()),
                )
                .into()
            }
            QuietScheduleMessage::FollowSchedule(message) => self
                .follow_schedule
                .update(message, config, clock, &self.state)
                .map(QuietScheduleMessage::FollowSchedule),
            QuietScheduleMessage::QuietFrom(ScheduleSliderMessage::Control(control)) => {
                self.update_slider(QuietSlider::Start, control).into()
            }
            QuietScheduleMessage::QuietUntil(ScheduleSliderMessage::Control(control)) => {
                self.update_slider(QuietSlider::End, control).into()
            }
            QuietScheduleMessage::ScreenOff(ScheduleSliderMessage::Control(control)) => {
                self.update_slider(QuietSlider::ScreenOff, control).into()
            }
            QuietScheduleMessage::QuietFrom(message) => self
                .quiet_from
                .update(message, config, clock, &self.state)
                .map(QuietScheduleMessage::QuietFrom),
            QuietScheduleMessage::QuietUntil(message) => self
                .quiet_until
                .update(message, config, clock, &self.state)
                .map(QuietScheduleMessage::QuietUntil),
            QuietScheduleMessage::ScreenOff(message) => self
                .screen_off
                .update(message, config, clock, &self.state)
                .map(QuietScheduleMessage::ScreenOff),
            QuietScheduleMessage::State(
                message @ (NodeStateMessage::Restore(_) | NodeStateMessage::Buses(_)),
            ) => {
                let restored = self.state.update(message.clone());
                NodeAction::Batch(vec![
                    restored,
                    self.forward_to_rows(&message, config, clock),
                ])
            }
            QuietScheduleMessage::State(message) => {
                let changed = self.state.update(message);
                if self.state.opening() == NodeOpening::Closed {
                    self.quiet_from.slider.close();
                    self.quiet_until.slider.close();
                    self.screen_off.slider.close();
                }
                NodeAction::Batch(vec![
                    changed,
                    self.forward_to_rows(&NodeStateMessage::GroupChanged, config, clock),
                ])
            }
        }
    }

    fn icon_view<'node>(&self, config: &Config) -> Element<'node, QuietScheduleMessage> {
        IconGlyph::from(self.face_icon()).view(config.theme.font.icon_size_px, text_color)
    }

    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, QuietScheduleMessage>> {
        let place = DrawPlacement::MenuRow(layout);
        [self.follow_schedule.state.menu_item(
            self.follow_schedule
                .view(config, clock, place, (), &self.state)
                .map(QuietScheduleMessage::FollowSchedule),
            &self.state,
        )]
        .into_iter()
        .chain(
            [QuietSlider::Start, QuietSlider::End, QuietSlider::ScreenOff].map(|slider| {
                let slider_row = self.slider_row(slider);
                slider_row.state.menu_item(
                    slider_row
                        .view(config, clock, place, (), &self.state)
                        .map(slider_message(slider)),
                    &self.state,
                )
            }),
        )
        .collect()
    }

    fn forward_to_rows(
        &mut self,
        message: &NodeStateMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<QuietScheduleMessage> {
        let group_state = self.state.clone();
        NodeAction::Batch(
            [self
                .follow_schedule
                .update(
                    FollowScheduleMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(QuietScheduleMessage::FollowSchedule)]
            .into_iter()
            .chain(
                [QuietSlider::Start, QuietSlider::End, QuietSlider::ScreenOff].map(|slider| {
                    self.slider_row_mut(slider)
                        .update(
                            ScheduleSliderMessage::State(message.clone()),
                            config,
                            clock,
                            &group_state,
                        )
                        .map(slider_message(slider))
                }),
            )
            .collect(),
        )
    }
}

impl PanelNode for QuietScheduleGroup {
    type Message = QuietScheduleMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, QuietScheduleMessage> {
        match placement {
            DrawPlacement::MenuHeader(layout) | DrawPlacement::MenuRow(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| self.icon_view(config))
                    .toggles(self.state.toggles(config, MenuRowEmphasis::Plain)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::Handle(_) => self.icon_view(config),
            DrawPlacement::PanelItem => row((self.state.pin == PinState::Pinned)
                .then(|| PanelItem::new(self.icon_view(config)).group_view(&self.state, config))
                .into_iter()
                .chain(
                    [
                        (self.follow_schedule.state.effective_pin(&self.state) == PinState::Pinned)
                            .then(|| {
                                self.follow_schedule
                                    .view(config, clock, DrawPlacement::PanelItem, (), &self.state)
                                    .map(QuietScheduleMessage::FollowSchedule)
                            }),
                        (self.quiet_from.state.effective_pin(&self.state) == PinState::Pinned)
                            .then(|| {
                                self.quiet_from
                                    .view(config, clock, DrawPlacement::PanelItem, (), &self.state)
                                    .map(QuietScheduleMessage::QuietFrom)
                            }),
                        (self.quiet_until.state.effective_pin(&self.state) == PinState::Pinned)
                            .then(|| {
                                self.quiet_until
                                    .view(config, clock, DrawPlacement::PanelItem, (), &self.state)
                                    .map(QuietScheduleMessage::QuietUntil)
                            }),
                        (self.screen_off.state.effective_pin(&self.state) == PinState::Pinned)
                            .then(|| {
                                self.screen_off
                                    .view(config, clock, DrawPlacement::PanelItem, (), &self.state)
                                    .map(QuietScheduleMessage::ScreenOff)
                            }),
                    ]
                    .into_iter()
                    .flatten(),
                ))
            .align_y(Alignment::Center)
            .into(),
        }
    }

    fn update(
        &mut self,
        message: QuietScheduleMessage,
        config: &Config,
        clock: Clock,
        _parent_state: Self::ParentState<'_>,
    ) -> NodeAction<QuietScheduleMessage> {
        let phase_before = self.phase;
        let screen_off_before = self.schedule().screen_off;
        let handled = self.handle(message, config, clock);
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
}
