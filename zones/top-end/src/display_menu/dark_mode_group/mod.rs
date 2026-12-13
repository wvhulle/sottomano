use std::sync::Arc;

use situo_client::LocationUpdate;
use sottomano_panel_nodes::group_indicators::node_tree::CardedNode;
use sottomano_surfaces::{
    background_runtime::background_work::pushed_subscription,
    hover_cards::hover_card_body::shown_hover_card::HoverCard,
};

mod appearance_requests;
mod auto_switch;
pub mod color_mode_switch;
mod offset_slider;
mod scheduled_switch_timer;
mod scheme_switching;
mod sqlite_dark_mode_schedule;

use std::{ops::RangeInclusive, time::Duration};

use corredo::{
    popovers::{MenuItem, MenuRow, MenuRowContent, MenuRowEmphasis, MenuRowLayout},
    theming::text_color,
};
use iced::{Alignment, Element, Subscription, Task, widget::row};
use sottomano_panel_nodes::{
    group_indicators::{
        node_tree::{
            BusLink, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeOpening,
            NodeStateMessage, PanelItem, PanelNode, PinState,
        },
        slider_control::ControlMessage,
        toggle_control::ToggleControl,
    },
    menu_update::ShellRequest,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
        weather_icons::WeatherIcon,
    },
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    shell_theme::menu_row_metrics::menu_metrics,
};
use sottomano_system_readings::{
    Source,
    desktop_notifications::appearance_requests::{AppearanceRequest, AppearanceStatus},
    login_session_presence::logind_manager,
    screen_brightness_color::{solar_switch_schedule::ColorMode, umbra_dark_mode::DarkMode},
    system_protocol_clients::dbus_desktop_buses::{DesktopBuses, SystemBus},
};
use sottomano_toml_config::Config;

pub use self::auto_switch::{AutoSwitchToggle, ScheduleStatus, SwitchDecision};
use self::{
    auto_switch::{AUTO_SWITCH_NAME, AutoSwitch, AutoSwitchMessage},
    color_mode_switch::{ColorModeSwitch, ColorModeSwitchMessage},
    offset_slider::{OffsetSlider, OffsetSliderMessage, new_offset_slider, time_delta_to_minutes},
    scheduled_switch_timer::SwitchTimer,
    sqlite_dark_mode_schedule::DarkModeSchedule,
};

const OFFSET_MINUTES: RangeInclusive<f32> = -120.0..=120.0;
const OFFSET_STEP_MINUTES: f32 = 5.0;
const SWITCH_TIMER_MARGIN: Duration = Duration::from_secs(1);

pub struct DarkModeGroup {
    pub color_mode: ColorModeSwitch,
    pub auto_switch: AutoSwitch,
    pub sunrise_offset: OffsetSlider,
    pub sunset_offset: OffsetSlider,
    switch_timer: SwitchTimer,
    pub state: GroupState,
    pub system_bus: BusLink<SystemBus>,
    pub published_status: AppearanceStatus,
}

#[derive(Debug, Clone)]
pub enum DarkModeMessage {
    ScheduleLoaded(DarkModeSchedule),
    LocationFix(Result<Arc<LocationUpdate>, <LocationUpdate as Source>::SourceError>),
    SwitchDue,
    SwitchScheme(ColorMode),
    Requested(AppearanceRequest),
    ColorMode(ColorModeSwitchMessage),
    AutoSwitch(AutoSwitchMessage),
    SunriseOffset(OffsetSliderMessage),
    SunsetOffset(OffsetSliderMessage),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for DarkModeMessage {
    fn from(message: NodeStateMessage) -> Self {
        DarkModeMessage::State(message)
    }
}

impl DarkModeGroup {
    #[must_use]
    pub fn new(clock: Clock) -> Self {
        let state = GroupState::from(IndicatorGroupIdentity::sole(IndicatorGroupFamily::DarkMode));
        let row_state = |name: NodeName| IndicatorState::from(state.row_key(name));
        let sunrise_slider = new_offset_slider("Sunrise offset", WeatherIcon::Sunrise);
        let sunset_slider = new_offset_slider("Sunset offset", WeatherIcon::Sunset);
        Self {
            color_mode: ColorModeSwitch {
                mode_toggle: ToggleControl::default(),
                state: row_state(NodeName::fixed(DarkMode::NAME)),
            },
            auto_switch: AutoSwitch {
                schedule: AutoSwitchToggle::new(clock),
                state: row_state(NodeName::fixed(AUTO_SWITCH_NAME)),
            },
            sunrise_offset: OffsetSlider {
                state: row_state(NodeName::Named(sunrise_slider.name.clone())),
                slider: sunrise_slider,
            },
            sunset_offset: OffsetSlider {
                state: row_state(NodeName::Named(sunset_slider.name.clone())),
                slider: sunset_slider,
            },
            switch_timer: SwitchTimer::Unarmed,
            system_bus: BusLink::Disconnected,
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

    pub fn resume_subscription(buses: &DesktopBuses) -> Subscription<DarkModeMessage> {
        Subscription::run_with(SystemBus::from(buses), logind_manager::resumes)
            .map(|()| DarkModeMessage::SwitchDue)
    }

    #[must_use]
    pub fn scheme(&self) -> ColorMode {
        self.color_mode
            .mode_toggle
            .sample
            .get()
            .map_or(ColorMode::Dark, |dark_mode| dark_mode.color_mode)
    }

    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, DarkModeMessage>> {
        let place = DrawPlacement::MenuRow(layout);
        let color_mode_row = self.color_mode.state.menu_item(
            self.color_mode
                .view(config, clock, place, (), &self.state)
                .map(DarkModeMessage::ColorMode),
            &self.state,
        );
        match self.color_mode.mode_toggle.sample.get() {
            Some(_) => vec![
                color_mode_row,
                self.auto_switch.state.menu_item(
                    self.auto_switch
                        .view(config, clock, place, (), &self.state)
                        .map(DarkModeMessage::AutoSwitch),
                    &self.state,
                ),
                self.sunrise_offset.state.menu_item(
                    self.sunrise_offset
                        .view(config, clock, place, (), &self.state)
                        .map(DarkModeMessage::SunriseOffset),
                    &self.state,
                ),
                self.sunset_offset.state.menu_item(
                    self.sunset_offset
                        .view(config, clock, place, (), &self.state)
                        .map(DarkModeMessage::SunsetOffset),
                    &self.state,
                ),
            ],
            None => vec![color_mode_row],
        }
    }

    fn handle(
        &mut self,
        message: DarkModeMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<DarkModeMessage> {
        match message {
            DarkModeMessage::ScheduleLoaded(saved) => {
                self.auto_switch.schedule.saved_schedule = saved;
                [ColorMode::Light, ColorMode::Dark]
                    .into_iter()
                    .for_each(|edge| {
                        let minutes =
                            time_delta_to_minutes(saved.sun_event_offsets.offset_for_mode(edge));
                        self.offset_slider_mut(edge)
                            .slider
                            .update(ControlMessage::Sample(minutes));
                    });
                NodeAction::None
            }
            DarkModeMessage::LocationFix(delivery) => {
                if let Ok(location) = delivery {
                    self.auto_switch
                        .schedule
                        .update_location(location.fix.position);
                }
                NodeAction::None
            }
            DarkModeMessage::SwitchDue => {
                let now = clock.utc();
                let decision = self.auto_switch.schedule.switch_decision_at(now);
                self.auto_switch.schedule.mark_checked(now);
                match decision {
                    SwitchDecision::Apply(mode) => self.apply_color_mode(mode).into(),
                    SwitchDecision::Hold => NodeAction::None,
                }
            }
            DarkModeMessage::SwitchScheme(mode) => self.apply_color_mode(mode).into(),
            DarkModeMessage::Requested(request) => self.follow_appearance_request(request, clock),
            DarkModeMessage::ColorMode(message) => self
                .color_mode
                .update(message, config, clock, &self.state)
                .map(DarkModeMessage::ColorMode),
            DarkModeMessage::AutoSwitch(message) => self
                .auto_switch
                .update(message, config, clock, &self.state)
                .map(DarkModeMessage::AutoSwitch),
            DarkModeMessage::SunriseOffset(OffsetSliderMessage::Control(control)) => {
                self.update_offset_slider(ColorMode::Light, control).into()
            }
            DarkModeMessage::SunsetOffset(OffsetSliderMessage::Control(control)) => {
                self.update_offset_slider(ColorMode::Dark, control).into()
            }
            DarkModeMessage::SunriseOffset(message) => self
                .sunrise_offset
                .update(message, config, clock, &self.state)
                .map(DarkModeMessage::SunriseOffset),
            DarkModeMessage::SunsetOffset(message) => self
                .sunset_offset
                .update(message, config, clock, &self.state)
                .map(DarkModeMessage::SunsetOffset),
            DarkModeMessage::State(
                message @ (NodeStateMessage::Restore(_) | NodeStateMessage::Buses(_)),
            ) => {
                self.system_bus.adopt(&message);
                let restored = self.state.update(message.clone());
                NodeAction::Batch(vec![
                    restored,
                    self.forward_to_rows(&message, config, clock),
                ])
            }
            DarkModeMessage::State(message) => {
                let opening_before = self.state.opening();
                let changed = self.state.update(message);
                if opening_before == NodeOpening::Opened
                    && self.state.opening() == NodeOpening::Closed
                {
                    self.sunrise_offset.slider.close();
                    self.sunset_offset.slider.close();
                }
                NodeAction::Batch(vec![
                    changed,
                    self.forward_to_rows(&NodeStateMessage::GroupChanged, config, clock),
                ])
            }
        }
    }

    fn forward_to_rows(
        &mut self,
        message: &NodeStateMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<DarkModeMessage> {
        NodeAction::Batch(vec![
            self.color_mode
                .update(
                    ColorModeSwitchMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(DarkModeMessage::ColorMode),
            self.auto_switch
                .update(
                    AutoSwitchMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(DarkModeMessage::AutoSwitch),
            self.sunrise_offset
                .update(
                    OffsetSliderMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(DarkModeMessage::SunriseOffset),
            self.sunset_offset
                .update(
                    OffsetSliderMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(DarkModeMessage::SunsetOffset),
        ])
    }
}

impl PanelNode for DarkModeGroup {
    type Message = DarkModeMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, DarkModeMessage> {
        fn icon_view<'node>(config: &Config) -> Element<'node, DarkModeMessage> {
            IconGlyph::from(Phosphor::MoonStars(Weight::Regular))
                .view(config.theme.font.icon_size_px, text_color)
        }

        match placement {
            DrawPlacement::MenuHeader(layout) | DrawPlacement::MenuRow(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config))
                    .toggles(self.state.toggles(config, MenuRowEmphasis::Plain)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::Handle(_) => icon_view(config),
            DrawPlacement::PanelItem => row((self.state.pin == PinState::Pinned)
                .then(|| PanelItem::new(icon_view(config)).group_view(&self.state, config))
                .into_iter()
                .chain(
                    [
                        (self.color_mode.state.effective_pin(&self.state) == PinState::Pinned)
                            .then(|| {
                                self.color_mode
                                    .view(config, clock, DrawPlacement::PanelItem, (), &self.state)
                                    .map(DarkModeMessage::ColorMode)
                            }),
                        (self.auto_switch.state.effective_pin(&self.state) == PinState::Pinned)
                            .then(|| {
                                self.auto_switch
                                    .view(config, clock, DrawPlacement::PanelItem, (), &self.state)
                                    .map(DarkModeMessage::AutoSwitch)
                            }),
                        (self.sunrise_offset.state.effective_pin(&self.state) == PinState::Pinned)
                            .then(|| {
                                self.sunrise_offset
                                    .view(config, clock, DrawPlacement::PanelItem, (), &self.state)
                                    .map(DarkModeMessage::SunriseOffset)
                            }),
                        (self.sunset_offset.state.effective_pin(&self.state) == PinState::Pinned)
                            .then(|| {
                                self.sunset_offset
                                    .view(config, clock, DrawPlacement::PanelItem, (), &self.state)
                                    .map(DarkModeMessage::SunsetOffset)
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
        message: DarkModeMessage,
        config: &Config,
        clock: Clock,
        _parent_state: Self::ParentState<'_>,
    ) -> NodeAction<DarkModeMessage> {
        let handled = self.handle(message, config, clock);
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

    fn subscription(
        &self,
        config: &Config,
        _parent_state: Self::ParentState<'_>,
    ) -> Subscription<DarkModeMessage> {
        Subscription::batch([
            self.system_bus
                .subscription(pushed_subscription::<LocationUpdate>)
                .map(DarkModeMessage::LocationFix),
            self.color_mode
                .subscription(config, &self.state)
                .map(DarkModeMessage::ColorMode),
        ])
    }
}

impl DarkModeGroup {
    #[must_use]
    pub fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::DarkMode.title())
    }

    #[must_use]
    pub fn card(&self, config: &Config, clock: Clock, row: &NodeName) -> Option<HoverCard> {
        match row {
            name if *name == self.color_mode.name() => {
                Some(self.color_mode.hover_card(config, clock, (), &self.state))
            }
            name if *name == self.auto_switch.name() => {
                Some(self.auto_switch.hover_card(config, clock, (), &self.state))
            }
            name if *name == self.sunrise_offset.name() => {
                Some(
                    self.sunrise_offset
                        .hover_card(config, clock, (), &self.state),
                )
            }
            name if *name == self.sunset_offset.name() => {
                Some(
                    self.sunset_offset
                        .hover_card(config, clock, (), &self.state),
                )
            }
            _ => None,
        }
    }
}
