use std::sync::Arc;

use sottomano_panel_nodes::group_indicators::node_tree::BusLink;
use sottomano_surfaces::background_runtime::background_work::pushed_subscription;
use sottomano_system_readings::{
    Source, screen_brightness_color::gammarelay_color_temperature::ColorTemperatureSource,
    system_protocol_clients::dbus_desktop_buses::SessionBus,
};
mod color_temperature_card;
mod color_temperature_rows;
mod gamma_slider;
mod gamma_writes;
mod sun_follow;

use std::{borrow::Cow, ops::RangeInclusive, rc::Rc};

use corredo::{
    popovers::{MenuRow, MenuRowContent},
    press_actions::MouseGesture,
    theming::text_color,
};
use iced::{
    Alignment, Element, Subscription,
    widget::{Space, row},
};
use sottomano_panel_nodes::group_indicators::{
    node_tree::{
        DrawPlacement, GestureResponse, GroupState, IndicatorState, Liveness, NodeAction,
        NodeGesture, NodeGestures, NodeOpening, NodeStateMessage, PanelItem, PanelNode, PinState,
        Presence,
    },
    slider_control::{ControlMessage, SliderControl, as_percent, percent_f},
    unit_switch::UnitSwitch,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::latest_source_value::LatestSourceValue,
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    shell_theme::menu_row_metrics::menu_metrics,
};
use sottomano_system_readings::screen_brightness_color::gammarelay_color_temperature::ColorTemperature;
use sottomano_toml_config::Config;
use uom::si::thermodynamic_temperature::kelvin;

use self::{
    gamma_slider::{GammaSlider, GammaSliderMessage},
    sun_follow::{SUN_FOLLOW, SunFollow, SunFollowMessage, user_service},
};

const PERCENT: RangeInclusive<f32> = 0.0..=100.0;
const DIM_STEP: f32 = 5.0;
const WARMTH_RANGE: RangeInclusive<f32> = 3000.0..=6500.0;
const WARMTH_STEP: f32 = 100.0;

pub struct ColorTemperatureGroup {
    pub gamma: LatestSourceValue<ColorTemperatureSource>,
    pub warmth: GammaSlider,
    pub dimming: GammaSlider,
    pub sun_follow: SunFollow,
    pub state: GroupState,
    pub session_bus: BusLink<SessionBus>,
}

#[derive(Debug, Clone)]
pub enum ColorTemperatureMessage {
    Gamma(Result<Arc<ColorTemperature>, <ColorTemperatureSource as Source>::SourceError>),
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
            session_bus: BusLink::Connecting,
            gamma: LatestSourceValue::default(),
            warmth: GammaSlider {
                setting_label: "Temperature",
                state: IndicatorState::from(
                    state.row_key(&NodeName::Named(warmth_slider.name.clone())),
                ),
                slider: warmth_slider,
            },
            dimming: GammaSlider {
                setting_label: "Dim",
                state: IndicatorState::from(
                    state.row_key(&NodeName::Named(dimming_slider.name.clone())),
                ),
                slider: dimming_slider,
            },
            sun_follow: SunFollow {
                switch: UnitSwitch::new(service_unit, SUN_FOLLOW, BusLink::Connecting),
                state: IndicatorState::from(state.row_key(&NodeName::Named(SUN_FOLLOW.name))),
            },
            state,
        }
    }

    fn headline_view<'node>(&self, config: &Config) -> Element<'node, ColorTemperatureMessage> {
        match GammaSlider::presence(&self.gamma) {
            Presence::Listed => self.warmth.readout_view(config),
            Presence::Unlisted => Space::new().into(),
        }
    }

    fn forward_to_rows(
        &mut self,
        message: &NodeStateMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ColorTemperatureMessage> {
        NodeAction::Batch(vec![
            self.warmth
                .update(
                    GammaSliderMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(ColorTemperatureMessage::Warmth),
            self.dimming
                .update(
                    GammaSliderMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(ColorTemperatureMessage::Dimming),
            self.sun_follow
                .update(
                    SunFollowMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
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
    type FromParent<'parent> = ();
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, ColorTemperatureMessage> {
        fn icon_view<'node>(config: &Config) -> Element<'node, ColorTemperatureMessage> {
            IconGlyph::from(Phosphor::ThermometerHot(Weight::Regular))
                .view(config.theme.font.icon_size_px, text_color)
        }

        match placement {
            DrawPlacement::MenuHeader(layout) | DrawPlacement::MenuRow(layout) => self
                .gestures(config, ())
                .menu_row(MenuRow::new(
                    MenuRowContent::new(self.name().to_string())
                        .icon(move |_engagement| icon_view(config))
                        .value(self.headline_view(config))
                        .toggles(self.state.toggles(config)),
                ))
                .view(layout, menu_metrics(config)),
            DrawPlacement::Handle(_) => self.gestures(config, ()).panel_item(
                row![icon_view(config), self.headline_view(config)]
                    .spacing(config.theme.spacing.item_gap)
                    .align_y(Alignment::Center)
                    .into(),
            ),
            DrawPlacement::PanelItem => row((self.state.pin == PinState::Pinned)
                .then(|| {
                    PanelItem::new(icon_view(config))
                        .value(self.headline_view(config))
                        .pressed_by(self.gestures(config, ()))
                        .group_view(&self.state, config)
                })
                .into_iter()
                .chain(
                    [
                        (self.warmth.state.effective_pin(&self.state) == PinState::Pinned
                            && GammaSlider::presence(&self.gamma) == Presence::Listed)
                            .then(|| {
                                self.warmth
                                    .view(
                                        config,
                                        clock,
                                        DrawPlacement::PanelItem,
                                        &self.gamma,
                                        &self.state,
                                    )
                                    .map(ColorTemperatureMessage::Warmth)
                            }),
                        (self.dimming.state.effective_pin(&self.state) == PinState::Pinned
                            && GammaSlider::presence(&self.gamma) == Presence::Listed)
                            .then(|| {
                                self.dimming
                                    .view(
                                        config,
                                        clock,
                                        DrawPlacement::PanelItem,
                                        &self.gamma,
                                        &self.state,
                                    )
                                    .map(ColorTemperatureMessage::Dimming)
                            }),
                        (self.sun_follow.state.effective_pin(&self.state) == PinState::Pinned
                            && self.sun_follow.presence() == Presence::Listed)
                            .then(|| {
                                self.sun_follow
                                    .view(config, clock, DrawPlacement::PanelItem, (), &self.state)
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
        _from_parent: Self::FromParent<'node>,
    ) -> NodeGestures<'node, ColorTemperatureMessage> {
        match GammaSlider::presence(&self.gamma) {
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
        _parent_state: Self::ParentState<'_>,
    ) -> NodeAction<ColorTemperatureMessage> {
        match message {
            ColorTemperatureMessage::Gamma(delivery) => {
                self.gamma.receive_pushed(delivery);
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
                .update(message, config, clock, &self.state)
                .map(ColorTemperatureMessage::Warmth),
            ColorTemperatureMessage::Dimming(message) => self
                .dimming
                .update(message, config, clock, &self.state)
                .map(ColorTemperatureMessage::Dimming),
            ColorTemperatureMessage::SunFollow(message) => self
                .sun_follow
                .update(message, config, clock, &self.state)
                .map(ColorTemperatureMessage::SunFollow),
            ColorTemperatureMessage::State(
                message
                @ (NodeStateMessage::Restore(_) | NodeStateMessage::BusConnectionChanged(_)),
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
                NodeAction::Batch(vec![
                    changed,
                    self.forward_to_rows(&NodeStateMessage::GroupChanged, config, clock),
                ])
            }
        }
    }

    fn subscription(
        &self,
        config: &Config,
        _parent_state: Self::ParentState<'_>,
    ) -> Subscription<ColorTemperatureMessage> {
        let readers_live = [
            self.warmth.state.liveness(&self.state),
            self.dimming.state.liveness(&self.state),
        ]
        .iter()
        .any(|liveness| *liveness != Liveness::Closed);
        let gamma_feed = if readers_live {
            self.session_bus
                .subscription(|session_bus| {
                    pushed_subscription(ColorTemperatureSource { session_bus })
                })
                .map(ColorTemperatureMessage::Gamma)
        } else {
            Subscription::none()
        };
        Subscription::batch([
            gamma_feed,
            self.sun_follow
                .subscription(config, &self.state)
                .map(ColorTemperatureMessage::SunFollow),
        ])
    }
}
