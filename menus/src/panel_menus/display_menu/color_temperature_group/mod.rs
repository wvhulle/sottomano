use iced::Element;
use sottomano_surfaces::{
    hover_cards::hover_card_body::hover_card_source_delivery::HoverCard,
    indicator_group_identity::{IndicatorGroupIdentity, IndicatorGroupTitle},
};

use self::{dim_row::DimRow, sun_follow_row::SunFollowRow, warmth_row::WarmthRow};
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
mod dim_row;
mod sun_follow_row;
mod warmth_row;

use std::ops::RangeInclusive;

use iced::{Subscription, Task};
use sottomano_surfaces::{
    background_runtime::{
        background_work::{first_delivery, snapshot_subscription},
        clock::Clock,
    },
    glyph_icons::phosphor::{Phosphor, Weight},
    indicator_group_identity::IndicatorGroupFamily,
};
use sottomano_system_commands::screen_brightness_color::gammarelay_color_writes;
use sottomano_system_readings::{
    SnapshotDelivery,
    container_run_state::RunChange,
    screen_brightness_color::gammarelay_color_temperature::ColorTemperature,
    system_protocol_clients::dbus_desktop_buses::DesktopBuses,
    systemd_units_journal::{ScopedSystemdUnit, SystemdUnitScope},
};
use sottomano_toml_config::Config;
use sun_follow_row::SUN_FOLLOW;
use uom::si::thermodynamic_temperature::kelvin;

use crate::group_indicators::{
    group_indicator::GroupIndicator,
    slider_control::{Action, ControlMessage, SliderControl, as_percent, percent_f},
    subscribed_snapshot::SubscribedSnapshot,
    unit_switch::{UnitSwitch, UnitSwitchMessage},
};

const PERCENT: RangeInclusive<f32> = 0.0..=100.0;
const DIM_STEP: f32 = 5.0;
const WARMTH_RANGE: RangeInclusive<f32> = 3000.0..=6500.0;
const WARMTH_STEP: f32 = 100.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorTemperatureBusRequest {
    Refresh,
}

pub struct ColorTemperatureGroup {
    gamma: SubscribedSnapshot<ColorTemperature>,
    dim: SliderControl,
    warmth: SliderControl,
    auto: UnitSwitch,
}

#[derive(Debug)]
pub enum ColorTemperatureMessage {
    ColorTemperature(SnapshotDelivery<ColorTemperature>),
    Auto(UnitSwitchMessage),
    DimCommitted(ControlMessage),
    WarmthCommitted(ControlMessage),
}

#[derive(Debug, Clone)]
pub enum ColorTemperatureInteraction {
    Dim(ControlMessage),
    Warmth(ControlMessage),
    AutoPressed,
    OnBuses(ColorTemperatureBusRequest),
}

fn user_service(unit_name: String) -> ScopedSystemdUnit {
    ScopedSystemdUnit {
        scope: SystemdUnitScope::UserSession,
        unit_name,
    }
}

impl ColorTemperatureGroup {
    #[must_use]
    pub fn new(service_unit_name: String) -> Self {
        Self {
            gamma: SubscribedSnapshot::default(),
            dim: SliderControl::new(
                "Screen dimming",
                PERCENT,
                Phosphor::CircleHalf(Weight::Regular),
            )
            .scroll_step(DIM_STEP)
            .readout(|value, _| format!("{}%", as_percent(value))),
            warmth: SliderControl::new(
                "Warmth",
                WARMTH_RANGE,
                Phosphor::ThermometerSimple(Weight::Regular),
            )
            .scroll_step(WARMTH_STEP)
            .slider_step(WARMTH_STEP)
            .readout(|value, _| format!("{}K", as_kelvin(value)))
            .label_with_gauge(|value, _| Some(format!("{}K", as_kelvin(value)))),
            auto: UnitSwitch::new(user_service(service_unit_name), SUN_FOLLOW),
        }
    }

    pub fn adopt_service(&mut self, service_unit_name: &str) {
        self.auto
            .adopt_unit(user_service(service_unit_name.to_owned()));
    }

    pub fn subscription(&self, buses: &DesktopBuses) -> Subscription<ColorTemperatureMessage> {
        Subscription::batch([
            snapshot_subscription::<ColorTemperature>(buses.clone())
                .map(ColorTemperatureMessage::ColorTemperature),
            self.auto
                .subscription(buses)
                .map(ColorTemperatureMessage::Auto),
        ])
    }

    pub fn on_buses(
        request: ColorTemperatureBusRequest,
        buses: &DesktopBuses,
    ) -> Task<ColorTemperatureMessage> {
        match request {
            ColorTemperatureBusRequest::Refresh => {
                first_delivery::<ColorTemperature>(buses.clone())
                    .map(ColorTemperatureMessage::ColorTemperature)
            }
        }
    }

    fn close_controls(&mut self) {
        self.dim.close();
        self.warmth.close();
    }

    pub fn group_collapsed(&mut self) {
        self.close_controls();
    }

    pub fn update(
        &mut self,
        message: ColorTemperatureMessage,
        clock: Clock,
    ) -> Task<ColorTemperatureMessage> {
        match message {
            ColorTemperatureMessage::ColorTemperature(sample) => {
                self.gamma.receive(sample, clock);
                if let Some(gamma) = self.gamma.get() {
                    self.dim
                        .update(ControlMessage::Sample(percent_f(gamma.brightness)));
                    self.warmth.update(ControlMessage::Sample(
                        gamma.temperature.get::<kelvin>() as f32
                    ));
                }
                Task::none()
            }
            ColorTemperatureMessage::Auto(unit_switch_message) => self
                .auto
                .update(unit_switch_message, clock)
                .map(ColorTemperatureMessage::Auto),
            ColorTemperatureMessage::DimCommitted(control_message) => {
                self.control_dim(control_message)
            }
            ColorTemperatureMessage::WarmthCommitted(control_message) => {
                self.control_warmth(control_message)
            }
        }
    }

    pub fn interact(
        &mut self,
        interaction: ColorTemperatureInteraction,
    ) -> Task<ColorTemperatureMessage> {
        match interaction {
            ColorTemperatureInteraction::Dim(control_message) => self.control_dim(control_message),
            ColorTemperatureInteraction::Warmth(control_message) => {
                self.control_warmth(control_message)
            }
            ColorTemperatureInteraction::AutoPressed => {
                self.auto.press().map(ColorTemperatureMessage::Auto)
            }
            ColorTemperatureInteraction::OnBuses(_) => Task::none(),
        }
    }

    fn control_dim(&mut self, control_message: ControlMessage) -> Task<ColorTemperatureMessage> {
        match self.dim.update(control_message) {
            Action::Opened => {
                self.warmth.close();
                Task::none()
            }
            Action::Commit(value) => ControlMessage::commit(
                "gamma dim",
                value,
                gammarelay_color_writes::set_brightness(as_percent(value)),
            )
            .map(ColorTemperatureMessage::DimCommitted),
            Action::None | Action::Right | Action::Adjust(_) => Task::none(),
        }
    }

    fn control_warmth(&mut self, control_message: ControlMessage) -> Task<ColorTemperatureMessage> {
        match self.warmth.update(control_message) {
            Action::Opened => {
                self.dim.close();
                Task::none()
            }
            Action::Commit(value) => self
                .auto
                .request(RunChange::Stop)
                .map(ColorTemperatureMessage::Auto)
                .chain(
                    ControlMessage::commit(
                        "gamma temperature",
                        value,
                        gammarelay_color_writes::set_temperature(as_kelvin(value)),
                    )
                    .map(ColorTemperatureMessage::WarmthCommitted),
                ),
            Action::None | Action::Right | Action::Adjust(_) => Task::none(),
        }
    }
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn as_kelvin(value: f32) -> u16 {
    value.round() as u16
}

#[derive(Clone, Copy)]
pub struct ColorTemperatureGroupNode<'model> {
    pub color_temperature: &'model ColorTemperatureGroup,
    pub config: &'model Config,
    pub node_states: &'model GroupMenuState,
}

impl<'model> ColorTemperatureGroupNode<'model> {
    #[must_use]
    pub fn identity(&self) -> IndicatorGroupIdentity {
        IndicatorGroupIdentity::sole(IndicatorGroupFamily::ColorTemperature)
    }

    #[must_use]
    pub fn title(&self) -> IndicatorGroupTitle {
        IndicatorGroupTitle::fixed(IndicatorGroupFamily::ColorTemperature.title())
    }

    fn header(&self, _clock: Clock) -> IndicatorGroupHeader<'model> {
        match self.color_temperature.gamma.get() {
            Some(_) => IndicatorGroupHeader::sole(
                IndicatorGroupFamily::ColorTemperature,
                self.color_temperature
                    .warmth
                    .indicator(self.config.calendar.locale)
                    .with_headline_glyph(Phosphor::ThermometerHot(Weight::Regular).into()),
            )
            .forwards_scroll("change the screen warmth", |delta| {
                ColorTemperatureInteraction::Warmth(ControlMessage::Scroll(delta))
            }),
            None => IndicatorGroupHeader::sole(
                IndicatorGroupFamily::ColorTemperature,
                GroupIndicator::glyph_only(
                    IndicatorGroupFamily::ColorTemperature.title(),
                    Phosphor::ThermometerHot(Weight::Regular).into(),
                ),
            ),
        }
    }
}

impl<'model> PanelNode<'model> for ColorTemperatureGroupNode<'model> {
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
        let color_temperature = self.color_temperature;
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
        color_temperature
            .warmth_rows(config)
            .into_iter()
            .map(|indicator| Box::new(WarmthRow { group, indicator }) as BoxedNode<'model>)
            .chain(
                color_temperature
                    .dim_rows(config)
                    .into_iter()
                    .map(|indicator| Box::new(DimRow { group, indicator }) as BoxedNode<'model>),
            )
            .chain(
                color_temperature
                    .sun_follow_rows()
                    .into_iter()
                    .map(|indicator| {
                        Box::new(SunFollowRow { group, indicator }) as BoxedNode<'model>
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
