mod dark_mode_row;
use iced::Element;
use sottomano_surfaces::{
    hover_cards::hover_card_body::hover_card_source_delivery::HoverCard,
    indicator_group_identity::{IndicatorGroupIdentity, IndicatorGroupTitle},
};

use self::dark_mode_row::DarkModeRow;
use crate::{
    group_indicators::{
        group_indicator::IndicatorRefresh,
        indicator_group_content::{GroupEvent, IndicatorGroupHeader},
        panel_node::{
            BoxedNode, Liveness, NodeAlerts, NodeKey, NodeOpening, NodePlacement, PanelNode,
        },
    },
    group_menus::group_menu_state::GroupMenuState,
};
mod auto_switch_indicator;
mod dark_mode_toggle_indicator;
mod offset_slider_indicator;
mod scheduled_switch_timer;
mod sqlite_dark_mode_schedule;
use std::{ops::RangeInclusive, time::Duration};

use chrono::{DateTime, Utc};
use iced::{Subscription, Task};
use sottomano_surfaces::{
    background_runtime::{
        background_work::{first_delivery, logged_failure_task, snapshot_subscription},
        clock::Clock,
    },
    glyph_icons::{
        phosphor::{Phosphor, Weight},
        weather_icons::WeatherIcon,
    },
    indicator_group_identity::IndicatorGroupFamily,
};
use sottomano_system_commands::screen_brightness_color::umbra_mode_writes::set_mode;
use sottomano_system_readings::{
    SnapshotDelivery,
    blocking_background_work::blocking,
    login_session_presence::logind_manager,
    screen_brightness_color::{solar_switch_schedule::ColorMode, umbra_dark_mode::DarkMode},
    system_protocol_clients::dbus_desktop_buses::DesktopBuses,
    weather::situo_location_fix::Location,
};
use sottomano_toml_config::Config;

use self::{
    offset_slider_indicator::{minutes_to_time_delta, new_offset_slider, time_delta_to_minutes},
    scheduled_switch_timer::SwitchTimer,
    sqlite_dark_mode_schedule::DarkModeSchedule,
};
use crate::{
    group_indicators::{
        group_indicator::GroupIndicator,
        slider_control::{Action, ControlMessage, SliderControl},
        subscribed_snapshot::CommandOutcome,
        toggle_control::{ToggleControl, ToggleMessage},
    },
    panel_menus::display_menu::dark_mode_group::auto_switch_indicator::{
        AutoSwitchToggle, SwitchDecision,
    },
};

const OFFSET_MINUTES: RangeInclusive<f32> = -120.0..=120.0;
const OFFSET_STEP_MINUTES: f32 = 5.0;
const SWITCH_TIMER_MARGIN: Duration = Duration::from_secs(1);
const DARK_MODE_GLYPH: Phosphor = Phosphor::Moon(Weight::Regular);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DarkModeSource {
    Mode,
    Location,
}

pub struct DarkModeGroup {
    mode_toggle: ToggleControl<DarkMode>,
    auto_switch_toggle: AutoSwitchToggle,
    sunrise_offset_slider: SliderControl,
    sunset_offset_slider: SliderControl,
    switch_timer: SwitchTimer,
}

#[derive(Debug)]
pub enum DarkModeMessage {
    ScheduleLoaded(DarkModeSchedule),
    LocationFix(SnapshotDelivery<Location>),
    SwitchDue,
    ModeToggle(ToggleMessage<DarkMode>),
    OffsetPersisted(ColorMode, ControlMessage),
}

#[derive(Debug, Clone)]
pub enum DarkModeInteraction {
    ModeTogglePressed,
    ToggleAutoSwitch,
    OffsetSlider(ColorMode, ControlMessage),
    SwitchScheme(ColorMode),
    Refresh(DarkModeSource),
}

impl DarkModeGroup {
    #[must_use]
    pub fn new(clock: Clock) -> Self {
        Self {
            mode_toggle: ToggleControl::default(),
            auto_switch_toggle: AutoSwitchToggle::new(clock),
            sunrise_offset_slider: new_offset_slider("Sunrise offset", WeatherIcon::Sunrise),
            sunset_offset_slider: new_offset_slider("Sunset offset", WeatherIcon::Sunset),
            switch_timer: SwitchTimer::Unarmed,
        }
    }
}

impl DarkModeGroup {
    pub fn load() -> Task<DarkModeMessage> {
        Task::perform(
            sqlite_dark_mode_schedule::load(),
            DarkModeMessage::ScheduleLoaded,
        )
    }

    pub fn subscription() -> Subscription<DarkModeMessage> {
        Subscription::batch([
            ToggleControl::<DarkMode>::subscription(()).map(DarkModeMessage::ModeToggle),
            snapshot_subscription::<Location>(()).map(DarkModeMessage::LocationFix),
        ])
    }

    pub fn resume_subscription(buses: &DesktopBuses) -> Subscription<DarkModeMessage> {
        Subscription::run_with(buses.clone(), logind_manager::resumes)
            .map(|()| DarkModeMessage::SwitchDue)
    }

    fn refresh(source: DarkModeSource) -> Task<DarkModeMessage> {
        match source {
            DarkModeSource::Mode => {
                ToggleControl::<DarkMode>::refresh(()).map(DarkModeMessage::ModeToggle)
            }
            DarkModeSource::Location => {
                first_delivery::<Location>(()).map(DarkModeMessage::LocationFix)
            }
        }
    }

    #[must_use]
    pub fn scheme(&self) -> ColorMode {
        self.mode_toggle
            .sample
            .get()
            .map_or(ColorMode::Dark, |dark_mode| dark_mode.color_mode)
    }

    fn close_controls(&mut self) {
        self.sunrise_offset_slider.close();
        self.sunset_offset_slider.close();
    }

    pub fn group_collapsed(&mut self) {
        self.close_controls();
    }

    pub fn update(&mut self, msg: DarkModeMessage, clock: Clock) -> Task<DarkModeMessage> {
        let handled = self.handle(msg, clock);
        Task::batch([handled, self.rearm_switch(clock)])
    }

    pub fn interact(
        &mut self,
        interaction: DarkModeInteraction,
        clock: Clock,
    ) -> Task<DarkModeMessage> {
        let handled = self.handle_interaction(interaction);
        Task::batch([handled, self.rearm_switch(clock)])
    }

    fn handle_interaction(&mut self, interaction: DarkModeInteraction) -> Task<DarkModeMessage> {
        match interaction {
            DarkModeInteraction::ModeTogglePressed => {
                self.mode_toggle.press().map(DarkModeMessage::ModeToggle)
            }
            DarkModeInteraction::ToggleAutoSwitch => {
                self.auto_switch_toggle.toggle_auto_switch();
                self.persist_saved_schedule()
            }
            DarkModeInteraction::OffsetSlider(edge, control_message) => {
                self.update_offset_slider(edge, control_message)
            }
            DarkModeInteraction::SwitchScheme(mode) => self.apply_color_mode(mode),
            DarkModeInteraction::Refresh(source) => Self::refresh(source),
        }
    }

    fn handle(&mut self, msg: DarkModeMessage, clock: Clock) -> Task<DarkModeMessage> {
        match msg {
            DarkModeMessage::ScheduleLoaded(saved) => {
                self.auto_switch_toggle.saved_schedule = saved;
                for edge in [ColorMode::Light, ColorMode::Dark] {
                    let minutes =
                        time_delta_to_minutes(saved.sun_event_offsets.offset_for_mode(edge));
                    self.offset_slider_for_mut(edge)
                        .update(ControlMessage::Sample(minutes));
                }
                Task::none()
            }
            DarkModeMessage::LocationFix(delivery) => {
                if let SnapshotDelivery::SnapshotDelivered {
                    snapshot_fetch: Ok(location),
                    ..
                } = delivery
                {
                    self.auto_switch_toggle.update_location(location.position());
                }
                Task::none()
            }
            DarkModeMessage::SwitchDue => self.switch_if_due(clock.utc()),
            DarkModeMessage::ModeToggle(m) => self
                .mode_toggle
                .update(m, clock)
                .map(DarkModeMessage::ModeToggle),
            DarkModeMessage::OffsetPersisted(edge, control_message) => {
                self.update_offset_slider(edge, control_message)
            }
        }
    }

    fn update_offset_slider(
        &mut self,
        edge: ColorMode,
        control_message: ControlMessage,
    ) -> Task<DarkModeMessage> {
        match self.offset_slider_for_mut(edge).update(control_message) {
            Action::Opened => {
                self.offset_slider_for_mut(edge.opposite_mode()).close();
                Task::none()
            }
            Action::Commit(value) => {
                let offsets = self
                    .auto_switch_toggle
                    .saved_schedule
                    .sun_event_offsets
                    .with_offset_for_mode(edge, minutes_to_time_delta(value));
                self.auto_switch_toggle.change_sun_event_offsets(offsets);
                Task::future(sqlite_dark_mode_schedule::save(
                    self.auto_switch_toggle.saved_schedule,
                ))
                .map(move |store_outcome| {
                    DarkModeMessage::OffsetPersisted(
                        edge,
                        ControlMessage::persisted(value, store_outcome),
                    )
                })
            }
            Action::None | Action::Right | Action::Adjust(_) => Task::none(),
        }
    }

    fn switch_if_due(&mut self, now: DateTime<Utc>) -> Task<DarkModeMessage> {
        let decision = self.auto_switch_toggle.switch_decision_at(now);
        self.auto_switch_toggle.mark_checked(now);
        match decision {
            SwitchDecision::Apply(mode) => self.apply_color_mode(mode),
            SwitchDecision::Hold => Task::none(),
        }
    }

    fn apply_color_mode(&mut self, mode: ColorMode) -> Task<DarkModeMessage> {
        self.mode_toggle.apply_command(CommandOutcome::Applied {
            expected_snapshot: DarkMode { color_mode: mode },
        });
        Task::future(blocking("umbra set", move || {
            if let Err(umbra_failure) = set_mode(mode) {
                tracing::warn!("umbra set {}: {umbra_failure}", mode.umbra_name());
            }
        }))
        .discard()
    }

    fn persist_saved_schedule(&self) -> Task<DarkModeMessage> {
        logged_failure_task(
            "dark mode schedule: save".to_owned(),
            sqlite_dark_mode_schedule::save(self.auto_switch_toggle.saved_schedule),
        )
    }

    fn offset_slider_for(&self, edge: ColorMode) -> &SliderControl {
        match edge {
            ColorMode::Light => &self.sunrise_offset_slider,
            ColorMode::Dark => &self.sunset_offset_slider,
        }
    }

    fn offset_slider_for_mut(&mut self, edge: ColorMode) -> &mut SliderControl {
        match edge {
            ColorMode::Light => &mut self.sunrise_offset_slider,
            ColorMode::Dark => &mut self.sunset_offset_slider,
        }
    }
}

#[derive(Clone, Copy)]
pub struct DarkModeGroupNode<'model> {
    pub dark_mode: &'model DarkModeGroup,
    pub config: &'model Config,
    pub node_states: &'model GroupMenuState,
}

impl<'model> DarkModeGroupNode<'model> {
    #[must_use]
    pub fn identity(&self) -> IndicatorGroupIdentity {
        IndicatorGroupIdentity::sole(IndicatorGroupFamily::DarkMode)
    }

    #[must_use]
    pub fn title(&self) -> IndicatorGroupTitle {
        IndicatorGroupTitle::fixed(IndicatorGroupFamily::DarkMode.title())
    }

    fn header(&self, _clock: Clock) -> IndicatorGroupHeader<'model> {
        IndicatorGroupHeader::sole(
            IndicatorGroupFamily::DarkMode,
            GroupIndicator::glyph_only(
                IndicatorGroupFamily::DarkMode.title(),
                Phosphor::MoonStars(Weight::Regular).into(),
            ),
        )
    }
}

impl<'model> PanelNode<'model> for DarkModeGroupNode<'model> {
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
        let dark_mode = self.dark_mode;
        let config = self.config;
        let locale = config.calendar.locale;
        let headline_card_sources = match self.node_states.hovered_headline(&self.identity()) {
            NodeOpening::Opened => self.header(clock).headline_indicator.section_nodes(
                &self.key(),
                Liveness::Pinned,
                self.config,
                clock,
            ),
            NodeOpening::Closed => Vec::new(),
        };
        dark_mode
            .mode_toggle
            .sample
            .indicator_rows(
                |held_snapshot| {
                    dark_mode
                        .mode_toggle_rows(held_snapshot)
                        .into_iter()
                        .chain([
                            dark_mode.auto_switch_row(clock, locale),
                            dark_mode.offset_slider_row(config, ColorMode::Light),
                            dark_mode.offset_slider_row(config, ColorMode::Dark),
                        ])
                        .collect()
                },
                DARK_MODE_GLYPH.into(),
            )
            .into_iter()
            .map(|indicator| Box::new(DarkModeRow { group, indicator }) as BoxedNode<'model>)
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
