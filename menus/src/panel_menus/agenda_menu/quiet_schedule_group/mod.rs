use iced::Element;
use sottomano_surfaces::{
    hover_cards::hover_card_body::hover_card_source_delivery::HoverCard,
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, IndicatorGroupTitle},
};
use sottomano_toml_config::Config;

use self::{follow_schedule_row::FollowScheduleRow, quiet_slider_row::QuietSliderRow};
use crate::{
    group_indicators::{
        group_indicator::{GroupIndicator, IndicatorRefresh},
        indicator_group_content::{GroupEvent, IndicatorGroupHeader},
        panel_node::{
            BoxedNode, Liveness, NodeAlerts, NodeKey, NodeOpening, NodePlacement, PanelNode,
        },
    },
    group_menus::group_menu_state::GroupMenuState,
};
mod clock_slider;
mod follow_schedule_row;
mod quiet_phase_timing;
mod quiet_schedule_rows;
mod quiet_slider_row;
pub mod quiet_window;
mod sqlite_quiet_hours;

use std::{ops::RangeInclusive, time::Duration};

use iced::{Subscription, Task};
use sottomano_surfaces::{
    background_runtime::{background_work::logged_failure_task, clock::Clock},
    glyph_icons::{
        phosphor::{Phosphor, Weight},
        weather_icons::WeatherIcon,
    },
    localized_text::localized_durations::duration_text,
};
use sottomano_system_readings::{
    login_session_presence::logind_manager,
    system_protocol_clients::dbus_desktop_buses::DesktopBuses,
};

use self::{
    clock_slider::{clock_at, clock_minutes, new_clock_slider, screen_off_at, screen_off_position},
    quiet_phase_timing::{EdgeTimer, QuietControl},
    quiet_window::{QuietPhase, QuietScheduleAdherence, QuietWindow},
    sqlite_quiet_hours::{QuietHoursSchedule, ScreenOffWhileQuiet},
};
use crate::{
    group_indicators::slider_control::{Action, ControlMessage, SliderControl},
    panel_menus::session_menu::idle_pause_groups::idle_notify_ladder::{
        IdleTimeout, MAX_POSITION, timeout_at,
    },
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
    ToggleFollowsSchedule,
    Slider(QuietSlider, ControlMessage),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuietChange {
    Unchanged,
    ScreenOffAfter(Duration),
    ScreenOffFollowsIdleTimer,
    Ended,
}

pub struct QuietUpdate {
    pub task: Task<QuietScheduleMessage>,
    pub change: QuietChange,
}

pub struct QuietScheduleGroup {
    schedule_adherence: QuietScheduleAdherence,
    start_slider: SliderControl,
    end_slider: SliderControl,
    screen_off_slider: SliderControl,
    control: QuietControl,
    pub phase: QuietPhase,
    edge_timer: EdgeTimer,
}

impl Default for QuietScheduleGroup {
    fn default() -> Self {
        let defaults = QuietHoursSchedule::default();
        let mut quiet_schedule_group = Self {
            schedule_adherence: defaults.schedule_adherence,
            start_slider: new_clock_slider("Quiet from", WeatherIcon::Sunset),
            end_slider: new_clock_slider("Quiet until", WeatherIcon::Sunrise),
            screen_off_slider: SliderControl::new(
                "Screen off while quiet",
                0.0..=MAX_POSITION,
                Phosphor::Monitor(Weight::Regular),
            )
            .readout(|value, locale| match timeout_at(value) {
                IdleTimeout::After(offset) => format!("+{}", duration_text(offset, locale)),
                IdleTimeout::Never => "∞".to_owned(),
            })
            .label(|value, locale| match timeout_at(value) {
                IdleTimeout::After(offset) => Some(format!("+{}", duration_text(offset, locale))),
                IdleTimeout::Never => None,
            }),
            control: QuietControl::Scheduled,
            phase: QuietPhase::Inactive,
            edge_timer: EdgeTimer::Disarmed,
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
        Subscription::run_with(buses.clone(), logind_manager::resumes)
            .map(|()| QuietScheduleMessage::EdgeDue)
    }

    #[must_use]
    pub fn schedule(&self) -> QuietHoursSchedule {
        QuietHoursSchedule {
            schedule_adherence: self.schedule_adherence,
            start: clock_at(
                self.start_slider
                    .expanding_slider
                    .synced_value
                    .reported_value(),
            ),
            end: clock_at(
                self.end_slider
                    .expanding_slider
                    .synced_value
                    .reported_value(),
            ),
            screen_off: screen_off_at(
                self.screen_off_slider
                    .expanding_slider
                    .synced_value
                    .reported_value(),
            ),
        }
    }

    fn requested_schedule(&self) -> QuietHoursSchedule {
        QuietHoursSchedule {
            schedule_adherence: self.schedule_adherence,
            start: clock_at(
                self.start_slider
                    .expanding_slider
                    .synced_value
                    .shown_value(),
            ),
            end: clock_at(self.end_slider.expanding_slider.synced_value.shown_value()),
            screen_off: screen_off_at(
                self.screen_off_slider
                    .expanding_slider
                    .synced_value
                    .shown_value(),
            ),
        }
    }

    fn adopt_schedule(&mut self, schedule: QuietHoursSchedule) {
        self.schedule_adherence = schedule.schedule_adherence;
        self.start_slider
            .update(ControlMessage::Sample(clock_minutes(schedule.start)));
        self.end_slider
            .update(ControlMessage::Sample(clock_minutes(schedule.end)));
        self.screen_off_slider
            .update(ControlMessage::Sample(screen_off_position(
                schedule.screen_off,
            )));
        self.screen_off_slider
            .update(ControlMessage::Activity(schedule.screen_off.into()));
    }

    fn window(&self) -> QuietWindow {
        let schedule = self.schedule();
        QuietWindow {
            start: schedule.start,
            end: schedule.end,
        }
    }

    pub fn update(&mut self, msg: QuietScheduleMessage, clock: Clock) -> QuietUpdate {
        let phase_before = self.phase;
        let screen_off_before = self.schedule().screen_off;
        let handled = self.handle(msg, clock);
        let now = clock.local();
        self.phase = self.phase_at(now);
        let change = self.quiet_change_since(phase_before, screen_off_before);
        QuietUpdate {
            task: Task::batch([handled, self.rearm_edge(now)]),
            change,
        }
    }

    fn quiet_change_since(
        &self,
        phase_before: QuietPhase,
        screen_off_before: ScreenOffWhileQuiet,
    ) -> QuietChange {
        let screen_off = self.schedule().screen_off;
        let screen_off_change = || match screen_off {
            ScreenOffWhileQuiet::After(timeout) => QuietChange::ScreenOffAfter(timeout),
            ScreenOffWhileQuiet::FollowsIdleTimer => QuietChange::ScreenOffFollowsIdleTimer,
        };
        match (phase_before, self.phase) {
            (QuietPhase::Active, QuietPhase::Inactive) => QuietChange::Ended,
            (QuietPhase::Inactive, QuietPhase::Active) => screen_off_change(),
            (QuietPhase::Active, QuietPhase::Active) if screen_off != screen_off_before => {
                screen_off_change()
            }
            (QuietPhase::Active, QuietPhase::Active)
            | (QuietPhase::Inactive, QuietPhase::Inactive) => QuietChange::Unchanged,
        }
    }

    fn handle(&mut self, msg: QuietScheduleMessage, clock: Clock) -> Task<QuietScheduleMessage> {
        match msg {
            QuietScheduleMessage::ScheduleLoaded(schedule) => {
                self.adopt_schedule(schedule);
                self.phase = self.phase_at(clock.local());
                Task::none()
            }
            QuietScheduleMessage::EdgeDue => {
                let now = clock.local();
                if self.manual_at(now).is_none() {
                    self.control = QuietControl::Scheduled;
                }
                Task::none()
            }
            QuietScheduleMessage::ToggleQuietNow => {
                self.toggle_quiet_now(clock.local());
                Task::none()
            }
            QuietScheduleMessage::ToggleFollowsSchedule => {
                self.schedule_adherence = self.schedule_adherence.toggled();
                self.control = QuietControl::Scheduled;
                logged_failure_task(
                    "quiet hours schedule: save".to_owned(),
                    sqlite_quiet_hours::save(self.requested_schedule()),
                )
            }
            QuietScheduleMessage::Slider(slider, control) => self.update_slider(slider, control),
        }
    }

    fn update_slider(
        &mut self,
        slider: QuietSlider,
        control: ControlMessage,
    ) -> Task<QuietScheduleMessage> {
        match self.slider_mut(slider).update(control) {
            Action::Opened => {
                self.close_sliders_except(slider);
                Task::none()
            }
            Action::Commit(value) => {
                if slider == QuietSlider::ScreenOff {
                    self.screen_off_slider
                        .update(ControlMessage::Activity(screen_off_at(value).into()));
                }
                Task::future(sqlite_quiet_hours::save(self.requested_schedule())).map(
                    move |store_outcome| {
                        QuietScheduleMessage::Slider(
                            slider,
                            ControlMessage::persisted(value, store_outcome),
                        )
                    },
                )
            }
            Action::None | Action::Right | Action::Adjust(_) => Task::none(),
        }
    }

    fn slider(&self, slider: QuietSlider) -> &SliderControl {
        match slider {
            QuietSlider::Start => &self.start_slider,
            QuietSlider::End => &self.end_slider,
            QuietSlider::ScreenOff => &self.screen_off_slider,
        }
    }

    fn slider_mut(&mut self, slider: QuietSlider) -> &mut SliderControl {
        match slider {
            QuietSlider::Start => &mut self.start_slider,
            QuietSlider::End => &mut self.end_slider,
            QuietSlider::ScreenOff => &mut self.screen_off_slider,
        }
    }

    fn close_sliders(&mut self) {
        self.start_slider.close();
        self.end_slider.close();
        self.screen_off_slider.close();
    }

    fn close_sliders_except(&mut self, kept: QuietSlider) {
        for slider in [QuietSlider::Start, QuietSlider::End, QuietSlider::ScreenOff] {
            if slider != kept {
                self.slider_mut(slider).close();
            }
        }
    }

    pub fn group_collapsed(&mut self) {
        self.close_sliders();
    }
}

#[derive(Clone, Copy)]
pub struct QuietScheduleGroupNode<'model> {
    pub quiet_schedule: &'model QuietScheduleGroup,
    pub config: &'model Config,
    pub node_states: &'model GroupMenuState,
}

impl<'model> QuietScheduleGroupNode<'model> {
    #[must_use]
    pub fn identity(&self) -> IndicatorGroupIdentity {
        IndicatorGroupIdentity::sole(IndicatorGroupFamily::QuietSchedule)
    }

    #[must_use]
    pub fn title(&self) -> IndicatorGroupTitle {
        IndicatorGroupTitle::fixed(IndicatorGroupFamily::QuietSchedule.title())
    }

    fn header(&self, _clock: Clock) -> IndicatorGroupHeader<'model> {
        IndicatorGroupHeader::sole(
            IndicatorGroupFamily::QuietSchedule,
            GroupIndicator::glyph_only(
                IndicatorGroupFamily::QuietSchedule.title(),
                self.quiet_schedule.face_icon().into(),
            ),
        )
    }
}

impl<'model> PanelNode<'model> for QuietScheduleGroupNode<'model> {
    fn key(&self) -> NodeKey {
        NodeKey::Group(self.identity())
    }

    fn liveness(&self) -> Liveness {
        self.node_states.liveness(&self.key())
    }

    fn alerts(&self, clock: Clock) -> NodeAlerts {
        self.header(clock).node_alerts()
    }

    fn children(&self, clock: Clock) -> Vec<BoxedNode<'model>> {
        let group = *self;
        let quiet_schedule = self.quiet_schedule;
        let config = self.config;
        let headline_card_sources = match self.node_states.hovered_headline(&self.identity()) {
            NodeOpening::Opened => self.header(clock).headline_indicator.section_nodes(
                &self.key(),
                Liveness::Pinned,
                self.config,
                clock,
            ),
            NodeOpening::Closed => Vec::new(),
        };
        [quiet_schedule.follow_schedule_row()]
            .into_iter()
            .map(|indicator| Box::new(FollowScheduleRow { group, indicator }) as BoxedNode<'model>)
            .chain(
                [
                    quiet_schedule.quiet_slider_row(config, QuietSlider::Start),
                    quiet_schedule.quiet_slider_row(config, QuietSlider::End),
                    quiet_schedule.quiet_slider_row(config, QuietSlider::ScreenOff),
                ]
                .into_iter()
                .map(|indicator| {
                    Box::new(QuietSliderRow { group, indicator }) as BoxedNode<'model>
                }),
            )
            .chain(headline_card_sources)
            .collect()
    }

    fn hover_card(&self, clock: Clock) -> Option<HoverCard> {
        self.header(clock).node_hover_card(self.node_states, clock)
    }

    fn refresh(&self, clock: Clock) -> IndicatorRefresh {
        self.header(clock).headline_indicator.refresh
    }

    fn view(
        self: Box<Self>,
        placement: NodePlacement,
        clock: Clock,
    ) -> Element<'model, GroupEvent> {
        let group = *self;
        group.header(clock).node_view(
            move || group.children(clock),
            group.config,
            group.node_states,
            placement,
            clock,
        )
    }
}
