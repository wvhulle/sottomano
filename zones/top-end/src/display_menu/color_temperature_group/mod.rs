use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    ops::{Index, RangeInclusive},
    rc::Rc,
};

use corredo::{press_actions::MouseGesture, theming::text_color};
use iced::Subscription;
use sottomano_panel_nodes::group_indicators::{
    indicator_drawing::readout_view,
    node_tree::{
        BusLink, ChildEvent, DrawPlacement, GestureResponse, GroupHeadline, GroupNode, GroupState,
        HeadlineValue, IndicatorNode, KeyedChildEvent, KeyedGroupMessage, Liveness, NodeAction,
        NodeOpening, NodeStateMessage, Presence, PressStates, group_state_changed,
        indicator_state_changed,
        panel_node::PanelNode,
        press_states::{PressNode, PressOffer},
    },
    slider_control::{ControlMessage, SliderControl, as_percent, percent_f},
    unit_switch::{UnitSwitch, UnitSwitchMessage},
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::latest_source_value::LatestSourceValue,
    indicator_group_key::IndicatorGroupFamily,
    indicator_keys::color_temperature_indicators::ColorTemperatureIndicatorKey,
    menu_handles::menu_group_keys::DisplayGroupKey,
};
use sottomano_system_readings::{
    Source,
    screen_brightness_color::gammarelay_color_temperature::{
        ColorTemperature, ColorTemperatureSource,
    },
};
use sottomano_toml_config::Config;
use uom::si::thermodynamic_temperature::kelvin;

use self::{
    gamma_slider::{GammaSetting, GammaSlider, gamma_presence, warmth_slider},
    gamma_writes::ColorTemperatureReadings,
    sun_follow::{SUN_FOLLOW, SunFollow, user_service},
};
use crate::display_menu::{DisplayInput, DisplayMenu, menu_routing::DisplayMenuMessage};

mod gamma_slider;
mod gamma_writes;
mod sun_follow;

const PERCENT: RangeInclusive<f32> = 0.0..=100.0;

pub struct ColorTemperatureGroup {
    pub readings: ColorTemperatureReadings,
    pub indicators:
        BTreeMap<ColorTemperatureIndicatorKey, Box<dyn IndicatorNode<ColorTemperatureGroup>>>,
    pub press_states: PressStates<ColorTemperatureGroup, ()>,
    pub state: GroupState,
}

#[derive(Clone, Copy)]
pub struct ColorTemperatureInput<'parent> {
    pub readings: &'parent ColorTemperatureReadings,
}

#[derive(Debug, Clone)]
pub enum ColorTemperatureIndicatorMessage {
    GammaControlled {
        setting: GammaSetting,
        control: ControlMessage,
    },
    SunFollow(UnitSwitchMessage),
    SunFollowPressed,
}

#[derive(Debug, Clone)]
pub enum ColorTemperatureMessage {
    Gamma(Result<ColorTemperature, <ColorTemperatureSource as Source>::SourceError>),
    GammaControlled {
        setting: GammaSetting,
        control: ControlMessage,
    },
    SunFollow(UnitSwitchMessage),
    Indicator(KeyedChildEvent<ColorTemperatureIndicatorKey, ColorTemperatureIndicatorMessage>),
    State(NodeStateMessage),
}

impl From<KeyedChildEvent<ColorTemperatureIndicatorKey, ColorTemperatureIndicatorMessage>>
    for ColorTemperatureMessage
{
    fn from(
        event: KeyedChildEvent<ColorTemperatureIndicatorKey, ColorTemperatureIndicatorMessage>,
    ) -> Self {
        ColorTemperatureMessage::Indicator(event)
    }
}

impl From<NodeStateMessage> for ColorTemperatureMessage {
    fn from(message: NodeStateMessage) -> Self {
        ColorTemperatureMessage::State(message)
    }
}

impl Index<ColorTemperatureIndicatorKey> for ColorTemperatureGroup {
    type Output = dyn IndicatorNode<ColorTemperatureGroup>;

    fn index(&self, key: ColorTemperatureIndicatorKey) -> &Self::Output {
        self.indicators[&key].as_ref()
    }
}

impl PanelNode for ColorTemperatureGroup {
    type ChildKey = ColorTemperatureIndicatorKey;
    type Child = dyn IndicatorNode<ColorTemperatureGroup>;
    type ChildMessage = ColorTemperatureIndicatorMessage;
    type ChildInput<'parent> = ColorTemperatureInput<'parent>;
    type Message = ColorTemperatureMessage;

    fn child_keys(&self) -> impl Iterator<Item = ColorTemperatureIndicatorKey> {
        self.indicators.keys().copied()
    }
}

impl Display for ColorTemperatureGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::ColorTemperature.title())
    }
}

impl ColorTemperatureGroup {
    #[must_use]
    pub fn new(config: &Config) -> Self {
        let state = GroupState::default();
        Self {
            readings: ColorTemperatureReadings {
                gamma: LatestSourceValue::default(),
                warmth: warmth_slider(),
                dimming: SliderControl::new(
                    GammaSetting::Dimming.title(),
                    PERCENT,
                    GammaSetting::Dimming.glyph(),
                )
                .readout(|value, _| format!("{}%", as_percent(value))),
                sun_follow: UnitSwitch::new(
                    user_service(config.launched_programs.color_temperature_service.clone()),
                    SUN_FOLLOW,
                    BusLink::Connecting,
                ),
                session_bus: BusLink::Connecting,
            },
            indicators: {
                let indicators: [(
                    ColorTemperatureIndicatorKey,
                    Box<dyn IndicatorNode<ColorTemperatureGroup>>,
                ); 3] = [
                    (
                        ColorTemperatureIndicatorKey::Warmth,
                        Box::new(GammaSlider::from(GammaSetting::Warmth)),
                    ),
                    (
                        ColorTemperatureIndicatorKey::Dimming,
                        Box::new(GammaSlider::from(GammaSetting::Dimming)),
                    ),
                    (
                        ColorTemperatureIndicatorKey::SunFollow,
                        Box::new(SunFollow::default()),
                    ),
                ];
                BTreeMap::from(indicators)
            },
            press_states: PressStates {
                current: |group, _input| match gamma_presence(&group.readings.gamma) {
                    Presence::Listed => PressOffer::Offered(()),
                    Presence::Unlisted => PressOffer::Unoffered,
                },
                presses: BTreeMap::from([(
                    (),
                    vec![PressNode {
                        gesture: MouseGesture::Scroll,
                        does: "change the screen warmth",
                        respond: |_group: &ColorTemperatureGroup, (), _input, _config| {
                            GestureResponse::Scrolls(Rc::new(|delta| {
                                ColorTemperatureMessage::GammaControlled {
                                    setting: GammaSetting::Warmth,
                                    control: ControlMessage::Scroll(delta),
                                }
                            }))
                        },
                    }],
                )]),
            },
            state,
        }
    }

    fn headline_value<'node>(
        &self,
        config: &Config,
    ) -> HeadlineValue<'node, ColorTemperatureMessage> {
        let warmth = &self.readings.warmth;
        match gamma_presence(&self.readings.gamma) {
            Presence::Listed => match readout_view(
                config,
                &warmth.indicator_face(config),
                &warmth.indicator_readout(config.calendar.locale),
            ) {
                Some(readout) => HeadlineValue::Shown(readout),
                None => HeadlineValue::Absent,
            },
            Presence::Unlisted => HeadlineValue::Absent,
        }
    }

    fn controlled(
        &mut self,
        setting: GammaSetting,
        control: ControlMessage,
        config: &Config,
    ) -> NodeAction<ColorTemperatureMessage> {
        match setting {
            GammaSetting::Warmth => self.readings.control_warmth(control),
            GammaSetting::Dimming => self
                .readings
                .control_dimming(control, config.sliders.scroll_step),
        }
    }

    fn sun_follow_changed(
        &mut self,
        message: UnitSwitchMessage,
        clock: Clock,
    ) -> NodeAction<ColorTemperatureMessage> {
        self.readings
            .sun_follow
            .update(message, clock)
            .map(ColorTemperatureMessage::SunFollow)
            .into()
    }
}

impl GroupNode for ColorTemperatureGroup {
    type Parent = DisplayMenu;

    fn group_state(&self) -> &GroupState {
        &self.state
    }

    fn child_input<'node>(
        &'node self,
        _input: DisplayInput<'node>,
    ) -> ColorTemperatureInput<'node> {
        ColorTemperatureInput {
            readings: &self.readings,
        }
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::ThermometerHot(Weight::Regular).into()
    }

    fn headline<'node>(
        &'node self,
        input: DisplayInput<'node>,
        config: &'node Config,
        _clock: Clock,
        _placement: DrawPlacement,
    ) -> GroupHeadline<'node, Self::Message> {
        GroupHeadline {
            title: self.to_string(),
            icon: self
                .node_glyph()
                .view(config.theme.font.icon_size_px, text_color),
            value: self.headline_value(config),
            gestures: self
                .press_states
                .offered(self, self.child_input(input), config),
        }
    }

    fn update(
        &mut self,
        group_key: &DisplayGroupKey,
        message: ColorTemperatureMessage,
        _input: DisplayInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ColorTemperatureMessage> {
        self.readings.sun_follow.adopt_unit(user_service(
            config.launched_programs.color_temperature_service.clone(),
        ));
        match message {
            ColorTemperatureMessage::Gamma(delivery) => {
                self.readings.gamma.receive(delivery, clock);
                if let Some(gamma) = self.readings.gamma.get() {
                    self.readings
                        .dimming
                        .update(ControlMessage::SourceReported(percent_f(gamma.brightness)));
                    self.readings.warmth.update(ControlMessage::SourceReported(
                        gamma.temperature.get::<kelvin>() as f32,
                    ));
                }
                NodeAction::None
            }
            ColorTemperatureMessage::GammaControlled { setting, control } => {
                self.controlled(setting, control, config)
            }
            ColorTemperatureMessage::SunFollow(message) => self.sun_follow_changed(message, clock),
            ColorTemperatureMessage::Indicator(KeyedChildEvent { key, event }) => match event {
                ChildEvent::Node(ColorTemperatureIndicatorMessage::GammaControlled {
                    setting,
                    control,
                }) => self.controlled(setting, control, config),
                ChildEvent::Node(ColorTemperatureIndicatorMessage::SunFollow(message)) => {
                    self.sun_follow_changed(message, clock)
                }
                ChildEvent::Node(ColorTemperatureIndicatorMessage::SunFollowPressed) => self
                    .readings
                    .sun_follow
                    .press()
                    .map(ColorTemperatureMessage::SunFollow)
                    .into(),
                ChildEvent::State(message) => indicator_state_changed(
                    &mut self.indicators,
                    key,
                    message,
                    group_key,
                    &self.state,
                ),
            },
            ColorTemperatureMessage::State(message) => {
                self.readings.session_bus.adopt(&message);
                self.readings.sun_follow.adopt_buses(&message);
                let changed =
                    group_state_changed(&mut self.indicators, message, group_key, &mut self.state);
                if self.state.opening() == NodeOpening::Closed {
                    self.readings.warmth.close();
                    self.readings.dimming.close();
                }
                changed
            }
        }
    }

    fn subscription(
        &self,
        input: DisplayInput<'_>,
        config: &Config,
    ) -> Subscription<ColorTemperatureMessage> {
        let gamma_feed = match self.liveness_among(
            [
                ColorTemperatureIndicatorKey::Warmth,
                ColorTemperatureIndicatorKey::Dimming,
            ],
            &self.state,
        ) {
            Liveness::Closed => Subscription::none(),
            Liveness::Open | Liveness::Shown => self
                .readings
                .session_bus
                .subscription(|session_bus| {
                    source_subscription(ColorTemperatureSource { session_bus })
                })
                .map(ColorTemperatureMessage::Gamma),
        };
        Subscription::batch([
            gamma_feed,
            self.indicator_subscriptions(self.child_input(input), &self.state, config),
        ])
    }
}

impl From<KeyedGroupMessage<DisplayGroupKey, ColorTemperatureMessage>> for DisplayMenuMessage {
    fn from(keyed: KeyedGroupMessage<DisplayGroupKey, ColorTemperatureMessage>) -> Self {
        DisplayMenuMessage::ColorTemperature(keyed.message)
    }
}

impl TryFrom<DisplayMenuMessage> for ColorTemperatureMessage {
    type Error = DisplayMenuMessage;

    fn try_from(message: DisplayMenuMessage) -> Result<Self, DisplayMenuMessage> {
        match message {
            DisplayMenuMessage::ColorTemperature(message) => Ok(message),
            other => Err(other),
        }
    }
}
