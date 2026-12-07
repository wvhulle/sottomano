use sottomano_surfaces::hover_cards::hover_card_body::hover_card_source_delivery::HoverCard;
use sottomano_system_readings::system_protocol_clients::dbus_desktop_buses::SessionBus;

use crate::group_indicators::node_tree::{BusLink, CardedNode, PlacedReading};
mod gamma_slider;
mod gamma_writes;
mod sun_follow;

use std::{borrow::Cow, ops::RangeInclusive, rc::Rc};

use corredo::{
    popovers::{MenuItem, MenuRow, MenuRowContent, MenuRowEmphasis, MenuRowLayout},
    press_actions::MouseGesture,
    theming::text_color,
};
use iced::{
    Alignment, Element, Subscription,
    widget::{Space, row},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    shell_theme::menu_row_metrics::menu_metrics,
};
use sottomano_system_readings::{
    SnapshotFetch, screen_brightness_color::gammarelay_color_temperature::ColorTemperature,
};
use sottomano_toml_config::Config;
use uom::si::thermodynamic_temperature::kelvin;

use self::{
    gamma_slider::{GammaSlider, GammaSliderMessage},
    sun_follow::{SUN_FOLLOW, SunFollow, SunFollowMessage, user_service},
};
use crate::group_indicators::{
    node_tree::{
        GestureResponse, GroupState, IndicatorState, Liveness, NodeAction, NodeGesture,
        NodeGestures, NodeOpening, NodePlace, NodeStateMessage, PanelItem, PanelNode, PinState,
        Presence,
    },
    slider_control::{ControlMessage, SliderControl, as_percent, percent_f},
    subscribed_snapshot::SubscribedSnapshot,
    unit_switch::UnitSwitch,
};

const PERCENT: RangeInclusive<f32> = 0.0..=100.0;
const DIM_STEP: f32 = 5.0;
const WARMTH_RANGE: RangeInclusive<f32> = 3000.0..=6500.0;
const WARMTH_STEP: f32 = 100.0;

pub struct ColorTemperatureGroup {
    pub gamma: SubscribedSnapshot<ColorTemperature>,
    pub warmth: GammaSlider,
    pub dimming: GammaSlider,
    pub sun_follow: SunFollow,
    pub state: GroupState,
    pub session_bus: BusLink<SessionBus>,
}

#[derive(Debug, Clone)]
pub enum ColorTemperatureMessage {
    Gamma(SnapshotFetch<ColorTemperature>),
    Warmth(GammaSliderMessage),
    Dimming(GammaSliderMessage),
    SunFollow(SunFollowMessage),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for ColorTemperatureMessage {
    fn from(message: NodeStateMessage) -> Self {
        ColorTemperatureMessage::State(message)
    }
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn as_kelvin(value: f32) -> u16 {
    value.round() as u16
}

impl ColorTemperatureGroup {
    #[must_use]
    pub fn new(config: &Config) -> Self {
        let state = GroupState::from(IndicatorGroupIdentity::sole(
            IndicatorGroupFamily::ColorTemperature,
        ));
        let warmth_slider = SliderControl::new(
            "Warmth",
            WARMTH_RANGE,
            Phosphor::ThermometerSimple(Weight::Regular),
        )
        .scroll_step(WARMTH_STEP)
        .slider_step(WARMTH_STEP)
        .readout(|value, _| format!("{}K", as_kelvin(value)))
        .label_with_gauge(|value, _| Some(format!("{}K", as_kelvin(value))));
        let dimming_slider = SliderControl::new(
            "Screen dimming",
            PERCENT,
            Phosphor::CircleHalf(Weight::Regular),
        )
        .scroll_step(DIM_STEP)
        .readout(|value, _| format!("{}%", as_percent(value)));
        let service_unit = user_service(config.launched_programs.color_temperature_service.clone());
        Self {
            session_bus: BusLink::Disconnected,
            gamma: SubscribedSnapshot::default(),
            warmth: GammaSlider {
                setting_label: "Temperature",
                state: IndicatorState::from(
                    state.row_key(NodeName::Named(warmth_slider.name.clone())),
                ),
                slider: warmth_slider,
            },
            dimming: GammaSlider {
                setting_label: "Dim",
                state: IndicatorState::from(
                    state.row_key(NodeName::Named(dimming_slider.name.clone())),
                ),
                slider: dimming_slider,
            },
            sun_follow: SunFollow {
                switch: UnitSwitch::new(service_unit, SUN_FOLLOW, BusLink::Disconnected),
                state: IndicatorState::from(state.row_key(NodeName::Named(SUN_FOLLOW.name))),
            },
            state,
        }
    }

    fn headline_view<'node>(&self, config: &Config) -> Element<'node, ColorTemperatureMessage> {
        match self.warmth.presence(&self.gamma) {
            Presence::Listed => self.warmth.readout_view(config),
            Presence::Unlisted => Space::new().into(),
        }
    }

    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, ColorTemperatureMessage>> {
        let place = NodePlace::MenuRow(layout);
        [
            (self.warmth.presence(&self.gamma) == Presence::Listed).then(|| {
                self.warmth.state.menu_item(
                    self.warmth
                        .view(
                            config,
                            clock,
                            PlacedReading {
                                reading: &self.gamma,
                                place,
                            },
                        )
                        .map(ColorTemperatureMessage::Warmth),
                )
            }),
            (self.dimming.presence(&self.gamma) == Presence::Listed).then(|| {
                self.dimming.state.menu_item(
                    self.dimming
                        .view(
                            config,
                            clock,
                            PlacedReading {
                                reading: &self.gamma,
                                place,
                            },
                        )
                        .map(ColorTemperatureMessage::Dimming),
                )
            }),
            (self.sun_follow.presence() == Presence::Listed).then(|| {
                self.sun_follow.state.menu_item(
                    self.sun_follow
                        .view(config, clock, place)
                        .map(ColorTemperatureMessage::SunFollow),
                )
            }),
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    fn forward_to_rows(
        &mut self,
        message: &NodeStateMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ColorTemperatureMessage> {
        NodeAction::Batch(vec![
            self.warmth
                .update(GammaSliderMessage::State(message.clone()), config, clock)
                .map(ColorTemperatureMessage::Warmth),
            self.dimming
                .update(GammaSliderMessage::State(message.clone()), config, clock)
                .map(ColorTemperatureMessage::Dimming),
            self.sun_follow
                .update(SunFollowMessage::State(message.clone()), config, clock)
                .map(ColorTemperatureMessage::SunFollow),
        ])
    }

    fn closed_controls(&mut self, opening_before: NodeOpening) {
        if opening_before == NodeOpening::Opened && self.state.opening() == NodeOpening::Closed {
            self.warmth.slider.close();
            self.dimming.slider.close();
        }
    }
}

impl PanelNode for ColorTemperatureGroup {
    type Message = ColorTemperatureMessage;
    type Input<'input> = NodePlace;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: NodePlace,
    ) -> Element<'node, ColorTemperatureMessage> {
        fn icon_view<'node>(config: &Config) -> Element<'node, ColorTemperatureMessage> {
            IconGlyph::from(Phosphor::ThermometerHot(Weight::Regular))
                .view(config.theme.font.icon_size_px, text_color)
        }

        match place {
            NodePlace::MenuHeader(layout) | NodePlace::MenuRow(layout) => self
                .gestures(config, place)
                .menu_row(MenuRow::new(
                    MenuRowContent::new(self.name().to_string())
                        .icon(move |_engagement| icon_view(config))
                        .value(self.headline_view(config))
                        .toggles(self.state.toggles(config, MenuRowEmphasis::Plain)),
                ))
                .view(layout, menu_metrics(config)),
            NodePlace::Handle(_) => self.gestures(config, place).panel_item(
                row![icon_view(config), self.headline_view(config)]
                    .spacing(config.theme.spacing.item_gap)
                    .align_y(Alignment::Center)
                    .into(),
            ),
            NodePlace::PanelItem => row((self.state.pin == PinState::Pinned)
                .then(|| {
                    PanelItem::new(icon_view(config))
                        .value(self.headline_view(config))
                        .pressed_by(self.gestures(config, place))
                        .group_view(&self.state, config)
                })
                .into_iter()
                .chain(
                    [
                        (self.warmth.state.effective_pin() == PinState::Pinned
                            && self.warmth.presence(&self.gamma) == Presence::Listed)
                            .then(|| {
                                self.warmth
                                    .view(
                                        config,
                                        clock,
                                        PlacedReading {
                                            reading: &self.gamma,
                                            place: NodePlace::PanelItem,
                                        },
                                    )
                                    .map(ColorTemperatureMessage::Warmth)
                            }),
                        (self.dimming.state.effective_pin() == PinState::Pinned
                            && self.dimming.presence(&self.gamma) == Presence::Listed)
                            .then(|| {
                                self.dimming
                                    .view(
                                        config,
                                        clock,
                                        PlacedReading {
                                            reading: &self.gamma,
                                            place: NodePlace::PanelItem,
                                        },
                                    )
                                    .map(ColorTemperatureMessage::Dimming)
                            }),
                        (self.sun_follow.state.effective_pin() == PinState::Pinned
                            && self.sun_follow.presence() == Presence::Listed)
                            .then(|| {
                                self.sun_follow
                                    .view(config, clock, NodePlace::PanelItem)
                                    .map(ColorTemperatureMessage::SunFollow)
                            }),
                    ]
                    .into_iter()
                    .flatten(),
                ))
            .align_y(Alignment::Center)
            .into(),
        }
    }

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        _input: Self::Input<'node>,
    ) -> NodeGestures<'node, ColorTemperatureMessage> {
        match self.warmth.presence(&self.gamma) {
            Presence::Listed => NodeGestures {
                gestures: vec![NodeGesture {
                    gesture: MouseGesture::Scroll,
                    does: Cow::Borrowed("change the screen warmth"),
                    response: GestureResponse::Scrolls(Rc::new(|delta| {
                        ColorTemperatureMessage::Warmth(GammaSliderMessage::Control(
                            ControlMessage::Scroll(delta),
                        ))
                    })),
                }],
            },
            Presence::Unlisted => NodeGestures::default(),
        }
    }

    fn update(
        &mut self,
        message: ColorTemperatureMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ColorTemperatureMessage> {
        match message {
            ColorTemperatureMessage::Gamma(delivery) => {
                self.gamma.receive(delivery, clock);
                if let Some(gamma) = self.gamma.get() {
                    self.dimming
                        .slider
                        .update(ControlMessage::Sample(percent_f(gamma.brightness)));
                    self.warmth.slider.update(ControlMessage::Sample(
                        gamma.temperature.get::<kelvin>() as f32,
                    ));
                }
                NodeAction::None
            }
            ColorTemperatureMessage::Warmth(GammaSliderMessage::Control(control)) => {
                self.control_warmth(control)
            }
            ColorTemperatureMessage::Dimming(GammaSliderMessage::Control(control)) => {
                self.control_dimming(control)
            }
            ColorTemperatureMessage::Warmth(message) => self
                .warmth
                .update(message, config, clock)
                .map(ColorTemperatureMessage::Warmth),
            ColorTemperatureMessage::Dimming(message) => self
                .dimming
                .update(message, config, clock)
                .map(ColorTemperatureMessage::Dimming),
            ColorTemperatureMessage::SunFollow(message) => self
                .sun_follow
                .update(message, config, clock)
                .map(ColorTemperatureMessage::SunFollow),
            ColorTemperatureMessage::State(
                message @ (NodeStateMessage::Restore(_) | NodeStateMessage::Buses(_)),
            ) => {
                self.session_bus.adopt(&message);

                let restored = self.state.update(message.clone());
                NodeAction::Batch(vec![
                    restored,
                    self.forward_to_rows(&message, config, clock),
                ])
            }
            ColorTemperatureMessage::State(message) => {
                self.session_bus.adopt(&message);

                let opening_before = self.state.opening();
                let changed = self.state.update(message);
                self.closed_controls(opening_before);
                let inherit = NodeStateMessage::Inherit(self.state.setting());
                NodeAction::Batch(vec![changed, self.forward_to_rows(&inherit, config, clock)])
            }
        }
    }

    fn subscription(&self, config: &Config) -> Subscription<ColorTemperatureMessage> {
        let readers_live = [self.warmth.state.liveness(), self.dimming.state.liveness()]
            .iter()
            .any(|liveness| *liveness != Liveness::Closed);
        let gamma_feed = if readers_live {
            self.session_bus
                .snapshot_subscription::<ColorTemperature>(|bus| bus)
                .map(ColorTemperatureMessage::Gamma)
        } else {
            Subscription::none()
        };
        Subscription::batch([
            gamma_feed,
            self.sun_follow
                .subscription(config)
                .map(ColorTemperatureMessage::SunFollow),
        ])
    }
}

impl ColorTemperatureGroup {
    #[must_use]
    pub fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::ColorTemperature.title())
    }

    #[must_use]
    pub fn card(&self, config: &Config, clock: Clock, row: &NodeName) -> Option<HoverCard> {
        match row {
            name if *name == self.warmth.name() => Some(self.warmth.hover_card(
                config,
                clock,
                PlacedReading {
                    reading: &self.gamma,
                    place: NodePlace::PanelItem,
                },
            )),
            name if *name == self.dimming.name() => Some(self.dimming.hover_card(
                config,
                clock,
                PlacedReading {
                    reading: &self.gamma,
                    place: NodePlace::PanelItem,
                },
            )),
            name if *name == self.sun_follow.name() => Some(self.sun_follow.hover_card(
                config,
                clock,
                NodePlace::PanelItem,
            )),
            _ => None,
        }
    }
}
