use std::{
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{
    popovers::{MenuItem, MenuRowLayout},
    theming::text_color,
};
use iced::{Element, Subscription, Task};
use sottomano_panel_nodes::{
    group_indicators::{
        node_tree::{
            CardOffer, ChildEvent, ChildNodes, DrawPlacement, GroupHeadline, GroupState,
            HeadlineValue, IndicatorNode, KeyedChildEvent, NodeAction, NodeGestures, NodeOpening,
            NodeStateMessage, panel_node::PanelNode,
        },
        slider_control::ControlMessage,
    },
    menu_update::{ScreenOffOverride, ShellRequest},
};
use sottomano_surfaces::{
    background_runtime::{background_work::logged_failure_task, clock::Clock},
    glyph_icons::icon_glyph::IconGlyph,
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupKey, NodeName},
    indicator_keys::quiet_schedule_indicators::QuietScheduleIndicatorKey,
    notification_toasts::toast_messages::NotificationMessage,
};
use sottomano_system_readings::{
    desktop_notifications::quiet_requests::{QuietRequest, QuietStatus},
    login_session_presence::logind_manager,
    system_protocol_clients::dbus_desktop_buses::SystemBus,
};
use sottomano_toml_config::Config;

use self::{
    clock_slider::{QuietSlider, QuietSliders, ScheduleSlider},
    follow_schedule::FollowSchedule,
    quiet_phase_timing::{EdgeTimer, QuietControl},
    quiet_window::{QuietPhase, QuietScheduleAdherence},
    sqlite_quiet_hours::{QuietHoursSchedule, ScreenOffWhileQuiet},
};

mod clock_slider;
mod follow_schedule;
mod quiet_phase_timing;
#[cfg(test)]
mod quiet_request_tests;
pub mod quiet_schedule_rows;
pub mod quiet_window;
mod schedule_settings;
mod sqlite_quiet_hours;

#[derive(Debug, Clone)]
pub enum QuietIndicatorMessage {
    FollowSchedulePressed,
    SliderChanged {
        slider: QuietSlider,
        control: ControlMessage,
    },
}

#[derive(Debug, Clone)]
pub enum QuietScheduleMessage {
    ScheduleLoaded(QuietHoursSchedule),
    EdgeDue,
    ToggleQuietNow,
    Requested(QuietRequest),
    SliderChanged {
        slider: QuietSlider,
        control: ControlMessage,
    },
    Indicator(KeyedChildEvent<QuietScheduleIndicatorKey, QuietIndicatorMessage>),
    State(NodeStateMessage),
}

#[derive(Clone, Copy)]
pub struct QuietScheduleInput<'parent> {
    pub schedule_adherence: QuietScheduleAdherence,
    pub sliders: &'parent QuietSliders,
}

pub struct QuietScheduleGroup {
    pub schedule_adherence: QuietScheduleAdherence,
    pub sliders: QuietSliders,
    pub indicators: ChildNodes<QuietScheduleGroup>,
    control: QuietControl,
    pub phase: QuietPhase,
    pub published_status: QuietStatus,
    edge_timer: EdgeTimer,
    pub state: GroupState,
}

impl From<KeyedChildEvent<QuietScheduleIndicatorKey, QuietIndicatorMessage>>
    for QuietScheduleMessage
{
    fn from(event: KeyedChildEvent<QuietScheduleIndicatorKey, QuietIndicatorMessage>) -> Self {
        QuietScheduleMessage::Indicator(event)
    }
}

impl From<NodeStateMessage> for QuietScheduleMessage {
    fn from(message: NodeStateMessage) -> Self {
        QuietScheduleMessage::State(message)
    }
}

impl Index<QuietScheduleIndicatorKey> for QuietScheduleGroup {
    type Output = dyn IndicatorNode<QuietScheduleGroup>;

    fn index(&self, key: QuietScheduleIndicatorKey) -> &Self::Output {
        &self.indicators[key]
    }
}

impl PanelNode for QuietScheduleGroup {
    type ChildKey = QuietScheduleIndicatorKey;
    type Child = dyn IndicatorNode<QuietScheduleGroup>;
    type ChildMessage = QuietIndicatorMessage;
    type ChildInput<'parent> = QuietScheduleInput<'parent>;
    type Message = QuietScheduleMessage;

    fn child_keys(&self) -> impl Iterator<Item = QuietScheduleIndicatorKey> {
        self.indicators.entries.keys().cloned()
    }
}

impl Display for QuietScheduleGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::QuietSchedule.title())
    }
}

impl Default for QuietScheduleGroup {
    fn default() -> Self {
        let defaults = QuietHoursSchedule::default();
        let state = GroupState::from(IndicatorGroupKey::sole(IndicatorGroupFamily::QuietSchedule));
        let mut quiet_schedule_group = Self {
            schedule_adherence: defaults.schedule_adherence,
            sliders: QuietSliders::default(),
            indicators: ChildNodes::default()
                .quiet(
                    &state,
                    QuietScheduleIndicatorKey::FollowSchedule,
                    FollowSchedule::default(),
                )
                .quiet(
                    &state,
                    QuietScheduleIndicatorKey::QuietFrom,
                    ScheduleSlider::from(QuietSlider::Start),
                )
                .quiet(
                    &state,
                    QuietScheduleIndicatorKey::QuietUntil,
                    ScheduleSlider::from(QuietSlider::End),
                )
                .quiet(
                    &state,
                    QuietScheduleIndicatorKey::ScreenOff,
                    ScheduleSlider::from(QuietSlider::ScreenOff),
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

    pub fn resume_subscription(system_bus: &SystemBus) -> Subscription<QuietScheduleMessage> {
        Subscription::run_with(system_bus.clone(), logind_manager::resumes)
            .map(|()| QuietScheduleMessage::EdgeDue)
    }

    fn input(&self) -> QuietScheduleInput<'_> {
        QuietScheduleInput {
            schedule_adherence: self.schedule_adherence,
            sliders: &self.sliders,
        }
    }

    fn toggle_schedule(&mut self) -> Task<QuietScheduleMessage> {
        self.schedule_adherence = self.schedule_adherence.toggled();
        self.control = QuietControl::Scheduled;
        logged_failure_task(
            "quiet hours schedule: save".to_owned(),
            sqlite_quiet_hours::save(self.requested_schedule()),
        )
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
            QuietScheduleMessage::Indicator(KeyedChildEvent { key, event }) => match event {
                ChildEvent::Node(QuietIndicatorMessage::FollowSchedulePressed) => {
                    self.toggle_schedule().into()
                }
                ChildEvent::Node(QuietIndicatorMessage::SliderChanged { slider, control }) => {
                    self.update_slider(slider, control).into()
                }
                ChildEvent::State(message) => {
                    self.indicators
                        .child_state_changed(key, message, &self.state)
                }
            },
            QuietScheduleMessage::State(message) => {
                let changed = self.indicators.state_changed(message, &mut self.state);
                if self.state.opening() == NodeOpening::Closed {
                    self.sliders.quiet_from.close();
                    self.sliders.quiet_until.close();
                    self.sliders.screen_off.close();
                }
                changed
            }
        }
    }

    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, QuietScheduleMessage>> {
        self.indicators
            .menu_rows(self.input(), &self.state, config, clock, layout)
    }

    #[must_use]
    pub fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
    ) -> Element<'node, QuietScheduleMessage> {
        let input = self.input();
        let icon =
            IconGlyph::from(self.face_icon()).view(config.theme.font.icon_size_px, text_color);
        self.indicators.group_view(
            GroupHeadline {
                title: self.to_string(),
                icon,
                value: HeadlineValue::Absent,
                gestures: NodeGestures::default(),
            },
            input,
            &self.state,
            config,
            clock,
            placement,
        )
    }

    #[must_use]
    pub fn card(&self, row: &NodeName, config: &Config, clock: Clock) -> CardOffer {
        self.indicators.named_card(row, self.input(), config, clock)
    }

    pub fn update(
        &mut self,
        message: QuietScheduleMessage,
        _config: &Config,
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
}
