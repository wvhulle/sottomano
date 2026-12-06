use std::rc::Rc;

use sottomano_surfaces::{
    indicator_group_identity::{IndicatorGroupIdentity, NodeName},
    shell_theme::status_look::StatusLook,
};

use crate::group_indicators::{
    glyph_headline::GlyphHeadline,
    indicator_drawing::NodeIcon,
    panel_node::{
        DynIndicator, ErasedIndicator, ErasedNode, GroupScroll, IndicatorGroup, PanelNode,
    },
    slider_control::slider_control_indicator::{SliderIndicator, SliderReadout},
    unit_switch::{ServiceReadiness, UnitSwitchNode},
};

mod dim;
mod sun_follow;
mod warmth;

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
use sun_follow::SUN_FOLLOW;
use uom::si::thermodynamic_temperature::kelvin;

use crate::group_indicators::{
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

impl<'model> PanelNode<'model> for &'model ColorTemperatureGroup {
    type Message = ColorTemperatureMessage;
    type Interaction = ColorTemperatureInteraction;
    type Child = ErasedNode<'model>;

    fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::ColorTemperature.title())
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::ThermometerHot(Weight::Regular).into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<ErasedNode<'model>> {
        let color_temperature = *self;
        let sliders = color_temperature.gamma.get().map(|_| {
            [
                ErasedIndicator(SliderIndicator {
                    slider: &color_temperature.warmth,
                    on_control: ColorTemperatureInteraction::Warmth,
                    describe: move |warmth| color_temperature.warmth_sections(warmth),
                })
                .into(),
                ErasedIndicator(SliderIndicator {
                    slider: &color_temperature.dim,
                    on_control: ColorTemperatureInteraction::Dim,
                    describe: move |dim| color_temperature.dim_sections(dim),
                })
                .into(),
            ]
        });
        sliders
            .into_iter()
            .flatten()
            .chain([ErasedIndicator(UnitSwitchNode {
                switch: &color_temperature.auto,
                readiness: ServiceReadiness::Serving,
                glyph: SUN_FOLLOW.icon.with_weight(Weight::Regular).into(),
                pressed: ColorTemperatureInteraction::AutoPressed,
                describe: move || color_temperature.auto.hover_card(ServiceReadiness::Serving),
            })
            .into()])
            .collect()
    }
}

impl<'model> IndicatorGroup<'model> for &'model ColorTemperatureGroup {
    type Headline = Box<dyn DynIndicator<'model> + 'model>;

    fn identity(&self) -> IndicatorGroupIdentity {
        IndicatorGroupIdentity::sole(IndicatorGroupFamily::ColorTemperature)
    }

    fn headline(&self) -> Box<dyn DynIndicator<'model> + 'model> {
        match self.gamma.get() {
            Some(_) => ErasedIndicator(SliderReadout {
                slider: &self.warmth,
            })
            .into(),
            None => ErasedIndicator(GlyphHeadline {
                name: NodeName::fixed(IndicatorGroupFamily::ColorTemperature.title()),
                status: StatusLook::default(),
            })
            .into(),
        }
    }

    fn scroll(&self) -> GroupScroll<'model, ColorTemperatureInteraction> {
        match self.gamma.get() {
            Some(_) => GroupScroll::Forwarded {
                does: "change the screen warmth",
                on_scroll: Rc::new(|delta| {
                    ColorTemperatureInteraction::Warmth(ControlMessage::Scroll(delta))
                }),
            },
            None => GroupScroll::NotForwarded,
        }
    }
}
