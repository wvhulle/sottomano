use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    ops::{Index, RangeInclusive},
    rc::Rc,
};

use corredo::{
    popovers::{MenuItem, MenuRowLayout},
    press_actions::MouseGesture,
    theming::text_color,
};
use iced::{Element, Subscription};
use sottomano_panel_nodes::group_indicators::{
    indicator_drawing::readout_view,
    node_tree::{
        BusLink, CardOffer, ChildEvent, ChildNodes, DrawPlacement, GestureResponse, GroupHeadline,
        GroupState, HeadlineValue, IndicatorNode, KeyedChildEvent, Liveness, NodeAction,
        NodeOpening, NodeStateMessage, Presence, PressStates,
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
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupKey, NodeName},
    indicator_keys::color_temperature_indicators::ColorTemperatureIndicatorKey,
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
    gamma_slider::{GammaSetting, GammaSlider, gamma_presence},
    gamma_writes::ColorTemperatureReadings,
    sun_follow::{SUN_FOLLOW, SunFollow, user_service},
};

mod gamma_slider;
mod gamma_writes;
mod sun_follow;

const PERCENT: RangeInclusive<f32> = 0.0..=100.0;
const WARMTH_RANGE: RangeInclusive<f32> = 3000.0..=6500.0;
const WARMTH_STEP: f32 = 100.0;

pub struct ColorTemperatureGroup {
    pub readings: ColorTemperatureReadings,
    pub indicators: ChildNodes<ColorTemperatureGroup>,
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
        &self.indicators[key]
    }
}

impl PanelNode for ColorTemperatureGroup {
    type ChildKey = ColorTemperatureIndicatorKey;
    type Child = dyn IndicatorNode<ColorTemperatureGroup>;
    type ChildMessage = ColorTemperatureIndicatorMessage;
    type ChildInput<'parent> = ColorTemperatureInput<'parent>;
    type Message = ColorTemperatureMessage;

    fn child_keys(&self) -> impl Iterator<Item = ColorTemperatureIndicatorKey> {
        self.indicators.entries.keys().copied()
    }
}

impl Display for ColorTemperatureGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::ColorTemperature.title())
    }
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn as_kelvin(value: f32) -> u16 {
    value.round() as u16
}

fn warmth_slider() -> SliderControl {
    SliderControl::new(
        GammaSetting::Warmth.title(),
        WARMTH_RANGE,
        Phosphor::ThermometerSimple(Weight::Regular),
    )
    .scroll_step(WARMTH_STEP)
    .slider_step(WARMTH_STEP)
    .readout(|value, _| format!("{}K", as_kelvin(value)))
    .label_with_gauge(|value, _| Some(format!("{}K", as_kelvin(value))))
}

impl ColorTemperatureGroup {
    #[must_use]
    pub fn new(config: &Config) -> Self {
        let state = GroupState::from(IndicatorGroupKey::sole(
            IndicatorGroupFamily::ColorTemperature,
        ));
        Self {
            readings: ColorTemperatureReadings {
                gamma: LatestSourceValue::default(),
                warmth: warmth_slider(),
                dimming: SliderControl::new(
                    GammaSetting::Dimming.title(),
                    PERCENT,
                    Phosphor::CircleHalf(Weight::Regular),
                )
                .readout(|value, _| format!("{}%", as_percent(value))),
                sun_follow: UnitSwitch::new(
                    user_service(config.launched_programs.color_temperature_service.clone()),
                    SUN_FOLLOW,
                    BusLink::Connecting,
                ),
                session_bus: BusLink::Connecting,
            },
            indicators: ChildNodes::default()
                .quiet(
                    &state,
                    ColorTemperatureIndicatorKey::Warmth,
                    GammaSlider::from(GammaSetting::Warmth),
                )
                .quiet(
                    &state,
                    ColorTemperatureIndicatorKey::Dimming,
                    GammaSlider::from(GammaSetting::Dimming),
                )
                .quiet(
                    &state,
                    ColorTemperatureIndicatorKey::SunFollow,
                    SunFollow::default(),
                ),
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

    fn input(&self) -> ColorTemperatureInput<'_> {
        ColorTemperatureInput {
            readings: &self.readings,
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

    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, ColorTemperatureMessage>> {
        self.indicators
            .menu_rows(self.input(), &self.state, config, clock, layout)
    }

    #[must_use]
    pub fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
    ) -> Element<'node, ColorTemperatureMessage> {
        self.indicators.group_view(
            GroupHeadline {
                title: self.to_string(),
                icon: IconGlyph::from(Phosphor::ThermometerHot(Weight::Regular))
                    .view(config.theme.font.icon_size_px, text_color),
                value: self.headline_value(config),
                gestures: self.press_states.offered(self, self.input(), config),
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

    pub fn update(
        &mut self,
        message: ColorTemperatureMessage,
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
                        .update(ControlMessage::Sample(percent_f(gamma.brightness)));
                    self.readings.warmth.update(ControlMessage::Sample(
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
                ChildEvent::State(message) => {
                    self.indicators
                        .child_state_changed(key, message, &self.state)
                }
            },
            ColorTemperatureMessage::State(message) => {
                self.readings.session_bus.adopt(&message);
                self.readings.sun_follow.adopt_buses(&message);
                let changed = self.indicators.state_changed(message, &mut self.state);
                if self.state.opening() == NodeOpening::Closed {
                    self.readings.warmth.close();
                    self.readings.dimming.close();
                }
                changed
            }
        }
    }

    pub fn subscription(&self, config: &Config) -> Subscription<ColorTemperatureMessage> {
        let gamma_feed = match self.indicators.liveness_among(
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
            self.indicators
                .subscription(self.input(), &self.state, config),
        ])
    }
}
