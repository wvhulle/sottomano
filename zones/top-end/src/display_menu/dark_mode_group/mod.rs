use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    ops::{Index, RangeInclusive},
    time::Duration,
};

use corredo::theming::text_color;
use iced::Subscription;
use situo_location_proxy::LocationUpdate;
use sottomano_panel_nodes::group_indicators::{
    node_tree::{
        ChildEvent, DrawPlacement, GroupHeadline, GroupNode, GroupState, HeadlineValue,
        IndicatorNode, KeyedChildEvent, KeyedGroupMessage, Liveness, NodeAction, NodeGestures,
        NodeStateMessage, group_state_changed, indicator_state_changed, panel_node::PanelNode,
    },
    slider_control::ControlMessage,
    toggle_control::ToggleMessage,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    indicator_group_key::IndicatorGroupFamily,
    indicator_keys::dark_mode_indicators::DarkModeIndicatorKey,
    menu_handles::menu_group_keys::DisplayGroupKey,
};
use sottomano_system_readings::{
    Source,
    desktop_notifications::appearance_requests::AppearanceRequest,
    screen_brightness_color::{solar_switch_schedule::ColorMode, umbra_dark_mode::DarkModeSource},
    weather::situo_location_fix::LocationUpdateSource,
};
use sottomano_toml_config::Config;

pub use self::auto_switch_schedule::{AutoSwitchToggle, ScheduleStatus, SwitchDecision};
use self::{
    auto_switch::AutoSwitch, color_mode_switch::ColorModeSwitch, dark_mode_readings::DarkModeInput,
    offset_slider::OffsetSlider, sqlite_dark_mode_schedule::DarkModeSchedule,
};
use crate::display_menu::{DisplayInput, DisplayMenu, menu_routing::DisplayMenuMessage};

mod appearance_requests;
mod auto_switch;
mod auto_switch_schedule;
mod color_mode_switch;
pub mod dark_mode_control;
mod dark_mode_readings;
mod offset_slider;
mod scheduled_switch_timer;
mod scheme_switching;
mod sqlite_dark_mode_schedule;

const OFFSET_MINUTES: RangeInclusive<f32> = -120.0..=120.0;
const OFFSET_STEP_MINUTES: f32 = 5.0;
const SWITCH_TIMER_MARGIN: Duration = Duration::from_secs(1);

pub struct DarkModeGroup {
    pub indicators: BTreeMap<DarkModeIndicatorKey, Box<dyn IndicatorNode<DarkModeGroup>>>,
    pub state: GroupState,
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
        self.indicators[&key].as_ref()
    }
}

impl PanelNode for DarkModeGroup {
    type ChildKey = DarkModeIndicatorKey;
    type Child = dyn IndicatorNode<DarkModeGroup>;
    type ChildMessage = DarkModeIndicatorMessage;
    type ChildInput<'parent> = DarkModeInput<'parent>;
    type Message = DarkModeMessage;

    fn child_keys(&self) -> impl Iterator<Item = DarkModeIndicatorKey> {
        self.indicators.keys().copied()
    }
}

impl Display for DarkModeGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::DarkMode.title())
    }
}

impl Default for DarkModeGroup {
    fn default() -> Self {
        let indicators: [(DarkModeIndicatorKey, Box<dyn IndicatorNode<DarkModeGroup>>); 4] = [
            (
                DarkModeIndicatorKey::ColorScheme,
                Box::new(ColorModeSwitch::default()),
            ),
            (
                DarkModeIndicatorKey::AutoSwitch,
                Box::new(AutoSwitch::default()),
            ),
            (
                DarkModeIndicatorKey::SunriseOffset,
                Box::new(OffsetSlider::from(ColorMode::Light)),
            ),
            (
                DarkModeIndicatorKey::SunsetOffset,
                Box::new(OffsetSlider::from(ColorMode::Dark)),
            ),
        ];
        Self {
            indicators: BTreeMap::from(indicators),
            state: GroupState::default(),
        }
    }
}

impl GroupNode for DarkModeGroup {
    type Parent = DisplayMenu;

    fn group_state(&self) -> &GroupState {
        &self.state
    }

    fn child_input<'node>(&'node self, input: DisplayInput<'node>) -> DarkModeInput<'node> {
        DarkModeInput {
            readings: input.dark_mode,
        }
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::MoonStars(Weight::Regular).into()
    }

    fn headline<'node>(
        &'node self,
        _input: DisplayInput<'node>,
        config: &'node Config,
        _clock: Clock,
        _placement: DrawPlacement,
    ) -> GroupHeadline<'node, Self::Message> {
        GroupHeadline {
            title: self.to_string(),
            icon: self
                .node_glyph()
                .view(config.theme.font.icon_size_px, text_color),
            value: HeadlineValue::Absent,
            gestures: NodeGestures::default(),
        }
    }

    fn update(
        &mut self,
        group_key: &DisplayGroupKey,
        message: DarkModeMessage,
        _input: DisplayInput<'_>,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<DarkModeMessage> {
        match message {
            DarkModeMessage::Indicator(KeyedChildEvent {
                key,
                event: ChildEvent::State(message),
            }) => {
                indicator_state_changed(&mut self.indicators, key, message, group_key, &self.state)
            }
            DarkModeMessage::State(message) => {
                group_state_changed(&mut self.indicators, message, group_key, &mut self.state)
            }
            _ => NodeAction::None,
        }
    }

    fn parent_reading_liveness(&self) -> Liveness {
        self.state.liveness()
    }

    fn subscription(
        &self,
        input: DisplayInput<'_>,
        config: &Config,
    ) -> Subscription<DarkModeMessage> {
        self.indicator_subscriptions(self.child_input(input), &self.state, config)
    }
}

impl From<KeyedGroupMessage<DisplayGroupKey, DarkModeMessage>> for DisplayMenuMessage {
    fn from(keyed: KeyedGroupMessage<DisplayGroupKey, DarkModeMessage>) -> Self {
        DisplayMenuMessage::DarkMode(keyed.message)
    }
}

impl TryFrom<DisplayMenuMessage> for DarkModeMessage {
    type Error = DisplayMenuMessage;

    fn try_from(message: DisplayMenuMessage) -> Result<Self, DisplayMenuMessage> {
        match message {
            DisplayMenuMessage::DarkMode(message) => Ok(message),
            other => Err(other),
        }
    }
}

pub use self::dark_mode_readings::DarkModeReadings;
