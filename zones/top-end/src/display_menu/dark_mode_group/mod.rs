use std::{
    fmt::{self, Display, Formatter},
    ops::{Index, RangeInclusive},
    time::Duration,
};

use corredo::{
    popovers::{MenuItem, MenuRowLayout},
    theming::text_color,
};
use iced::{Element, Subscription, Task};
use situo_location_proxy::LocationUpdate;
use sottomano_panel_nodes::{
    group_indicators::{
        node_tree::{
            CardOffer, ChildEvent, ChildNodes, DrawPlacement, GroupHeadline, GroupState,
            HeadlineValue, IndicatorNode, KeyedChildEvent, NodeAction, NodeGestures, NodeOpening,
            NodeStateMessage, panel_node::PanelNode,
        },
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
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupKey, NodeName},
    indicator_keys::dark_mode_indicators::DarkModeIndicatorKey,
};
use sottomano_system_readings::{
    Source,
    desktop_notifications::appearance_requests::{AppearanceRequest, AppearanceStatus},
    login_session_presence::logind_manager,
    screen_brightness_color::{solar_switch_schedule::ColorMode, umbra_dark_mode::DarkModeSource},
    system_protocol_clients::dbus_desktop_buses::SystemBus,
    weather::situo_location_fix::LocationUpdateSource,
};
use sottomano_toml_config::Config;

pub use self::auto_switch_schedule::{AutoSwitchToggle, ScheduleStatus, SwitchDecision};
use self::{
    auto_switch::AutoSwitch,
    color_mode_switch::ColorModeSwitch,
    dark_mode_readings::{DarkModeInput, DarkModeReadings},
    offset_slider::{OffsetSlider, time_delta_to_minutes},
    scheduled_switch_timer::SwitchTimer,
    sqlite_dark_mode_schedule::DarkModeSchedule,
};

mod appearance_requests;
mod auto_switch;
mod auto_switch_schedule;
mod color_mode_switch;
mod dark_mode_readings;
mod offset_slider;
mod scheduled_switch_timer;
mod scheme_switching;
mod sqlite_dark_mode_schedule;

const OFFSET_MINUTES: RangeInclusive<f32> = -120.0..=120.0;
const OFFSET_STEP_MINUTES: f32 = 5.0;
const SWITCH_TIMER_MARGIN: Duration = Duration::from_secs(1);

pub struct DarkModeGroup {
    pub readings: DarkModeReadings,
    pub indicators: ChildNodes<DarkModeGroup>,
    switch_timer: SwitchTimer,
    pub state: GroupState,
    pub published_status: AppearanceStatus,
}

#[derive(Debug, Clone)]
pub enum DarkModeIndicatorMessage {
    ColorModePressed,
    AutoSwitchPressed,
    OffsetControlled {
        edge: ColorMode,
        control: ControlMessage,
    },
}

#[derive(Debug, Clone)]
pub enum DarkModeMessage {
    ScheduleLoaded(DarkModeSchedule),
    LocationFix(Result<LocationUpdate, <LocationUpdateSource as Source>::SourceError>),
    SwitchDue,
    Requested(AppearanceRequest),
    ColorMode(ToggleMessage<DarkModeSource>),
    OffsetControlled {
        edge: ColorMode,
        control: ControlMessage,
    },
    Indicator(KeyedChildEvent<DarkModeIndicatorKey, DarkModeIndicatorMessage>),
    State(NodeStateMessage),
}

impl From<KeyedChildEvent<DarkModeIndicatorKey, DarkModeIndicatorMessage>> for DarkModeMessage {
    fn from(event: KeyedChildEvent<DarkModeIndicatorKey, DarkModeIndicatorMessage>) -> Self {
        DarkModeMessage::Indicator(event)
    }
}

impl From<NodeStateMessage> for DarkModeMessage {
    fn from(message: NodeStateMessage) -> Self {
        DarkModeMessage::State(message)
    }
}

impl Index<DarkModeIndicatorKey> for DarkModeGroup {
    type Output = dyn IndicatorNode<DarkModeGroup>;

    fn index(&self, key: DarkModeIndicatorKey) -> &Self::Output {
        &self.indicators[key]
    }
}

impl PanelNode for DarkModeGroup {
    type ChildKey = DarkModeIndicatorKey;
    type Child = dyn IndicatorNode<DarkModeGroup>;
    type ChildMessage = DarkModeIndicatorMessage;
    type ChildInput<'parent> = DarkModeInput<'parent>;
    type Message = DarkModeMessage;

    fn child_keys(&self) -> impl Iterator<Item = DarkModeIndicatorKey> {
        self.indicators.entries.keys().copied()
    }
}

impl Display for DarkModeGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::DarkMode.title())
    }
}

impl DarkModeGroup {
    #[must_use]
    pub fn new(clock: Clock) -> Self {
        let state = GroupState::from(IndicatorGroupKey::sole(IndicatorGroupFamily::DarkMode));
        Self {
            readings: DarkModeReadings::from(clock),
            indicators: ChildNodes::default()
                .quiet(
                    &state,
                    DarkModeIndicatorKey::ColorScheme,
                    ColorModeSwitch::default(),
                )
                .quiet(
                    &state,
                    DarkModeIndicatorKey::AutoSwitch,
                    AutoSwitch::default(),
                )
                .quiet(
                    &state,
                    DarkModeIndicatorKey::SunriseOffset,
                    OffsetSlider::from(ColorMode::Light),
                )
                .quiet(
                    &state,
                    DarkModeIndicatorKey::SunsetOffset,
                    OffsetSlider::from(ColorMode::Dark),
                ),
            switch_timer: SwitchTimer::Unarmed,
            state,
            published_status: AppearanceStatus::default(),
        }
    }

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

    fn input(&self) -> DarkModeInput<'_> {
        DarkModeInput {
            readings: &self.readings,
        }
    }

    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, DarkModeMessage>> {
        self.indicators
            .menu_rows(self.input(), &self.state, config, clock, layout)
    }

    #[must_use]
    pub fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
    ) -> Element<'node, DarkModeMessage> {
        self.indicators.group_view(
            GroupHeadline {
                title: self.to_string(),
                icon: IconGlyph::from(Phosphor::MoonStars(Weight::Regular))
                    .view(config.theme.font.icon_size_px, text_color),
                value: HeadlineValue::Absent,
                gestures: NodeGestures::default(),
            },
            self.input(),
            &self.state,
            config,
            clock,
            placement,
        )
    }

    #[must_use]
    pub fn card(&self, config: &Config, clock: Clock, row: &NodeName) -> CardOffer {
        self.indicators.named_card(row, self.input(), config, clock)
    }

    fn indicator_changed(
        &mut self,
        key: DarkModeIndicatorKey,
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
            ChildEvent::State(message) => {
                self.indicators
                    .child_state_changed(key, message, &self.state)
            }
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
                        self.readings.offsets[edge].update(ControlMessage::Sample(minutes));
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
            DarkModeMessage::Indicator(KeyedChildEvent { key, event }) => {
                self.indicator_changed(key, event)
            }
            DarkModeMessage::State(message) => {
                let changed = self.indicators.state_changed(message, &mut self.state);
                if self.state.opening() == NodeOpening::Closed {
                    self.readings.offsets.sunrise.close();
                    self.readings.offsets.sunset.close();
                }
                changed
            }
        }
    }

    pub fn update(
        &mut self,
        message: DarkModeMessage,
        clock: Clock,
    ) -> NodeAction<DarkModeMessage> {
        let handled = self.handle(message, clock);
        let status = self.appearance_status(clock);
        let status_report = if status == self.published_status {
            NodeAction::None
        } else {
            self.published_status = status;
            NodeAction::Shell(ShellRequest::AppearanceStatus(status))
        };
        NodeAction::Batch(vec![
            handled,
            self.rearm_switch(clock).into(),
            status_report,
        ])
    }

    pub fn subscription(&self, config: &Config) -> Subscription<DarkModeMessage> {
        Subscription::batch([
            source_subscription(DarkModeSource)
                .map(|delivery| DarkModeMessage::ColorMode(ToggleMessage::Sample(delivery))),
            self.indicators
                .subscription(self.input(), &self.state, config),
        ])
    }
}
