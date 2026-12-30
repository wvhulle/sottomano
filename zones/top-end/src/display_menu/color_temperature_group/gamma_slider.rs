use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::{Index, RangeInclusive},
    rc::Rc,
};

use corredo::{
    popovers::ControlledValue,
    press_actions::{MouseGesture, PressAction},
};
use iced::Element;
use sottomano_panel_nodes::group_indicators::{
    node_tree::{
        ChildState, GestureResponse, IndicatorNode, NodeGestures, NodeValue, Presence, PressStates,
        SectionNode,
        panel_node::PanelNode,
        press_states::{PressNode, PressOffer},
    },
    slider_control::{ControlMessage, SliderControl, SliderShownIndicator},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{SectionBody, dictionary_table},
        latest_source_value::LatestSourceValue,
        value_cells::LabeledValue,
    },
    shell_theme::engaged_looks::status_glyph,
};
use sottomano_system_readings::{
    Source, screen_brightness_color::gammarelay_color_temperature::ColorTemperatureSource,
};
use sottomano_toml_config::Config;

use super::{ColorTemperatureGroup, ColorTemperatureIndicatorMessage, ColorTemperatureInput};

const WARMTH_RANGE: RangeInclusive<f32> = 3000.0..=6500.0;
const WARMTH_STEP: f32 = 100.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GammaSetting {
    Warmth,
    Dimming,
}

impl GammaSetting {
    pub(super) const fn title(self) -> &'static str {
        match self {
            GammaSetting::Warmth => "Warmth",
            GammaSetting::Dimming => "Screen dimming",
        }
    }

    pub(super) const fn glyph(self) -> Phosphor {
        match self {
            GammaSetting::Warmth => Phosphor::ThermometerSimple(Weight::Regular),
            GammaSetting::Dimming => Phosphor::CircleHalf(Weight::Regular),
        }
    }

    const fn reading_label(self) -> &'static str {
        match self {
            GammaSetting::Warmth => "Temperature",
            GammaSetting::Dimming => "Dim",
        }
    }
}

pub fn gamma_presence(gamma: &LatestSourceValue<ColorTemperatureSource>) -> Presence {
    match NodeValue::from(gamma) {
        NodeValue::Fresh(_) | NodeValue::Stale(_) => Presence::Listed,
        NodeValue::Missing(_) => Presence::Unlisted,
    }
}

pub struct GammaSlider {
    pub state: ChildState,
    pub setting: GammaSetting,
    pub sections: BTreeMap<GammaSection, SectionNode<GammaSlider>>,
    pub press_states: PressStates<GammaSlider, ()>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GammaSection {
    Reading,
}

impl From<GammaSetting> for GammaSlider {
    fn from(setting: GammaSetting) -> Self {
        Self {
            state: ChildState::default(),
            setting,
            sections: BTreeMap::from([(
                GammaSection::Reading,
                SectionNode::<GammaSlider>::listed(
                    ColorTemperatureSource::NAME,
                    |node, input, _config, _clock| {
                        input.readings.gamma.section(|_gamma| {
                            SectionBody::from(dictionary_table([LabeledValue::new(
                                node.setting.reading_label(),
                                input.readings[node.setting].readout_cell(),
                            )]))
                        })
                    },
                ),
            )]),
            press_states: PressStates {
                current: |_node, _input| PressOffer::Offered(()),
                presses: BTreeMap::from([(
                    (),
                    vec![PressNode {
                        gesture: MouseGesture::Scroll,
                        does: "change the value",
                        respond: |node: &GammaSlider, (), _input, _config| {
                            let changed = node.changed();
                            GestureResponse::Scrolls(Rc::new(move |delta| {
                                changed(ControlMessage::Scroll(delta))
                            }))
                        },
                    }],
                )]),
            },
        }
    }
}

impl GammaSlider {
    fn changed(&self) -> impl Fn(ControlMessage) -> ColorTemperatureIndicatorMessage + 'static {
        let setting = self.setting;
        move |control| ColorTemperatureIndicatorMessage::GammaControlled { setting, control }
    }
}

impl Display for GammaSlider {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.setting.title())
    }
}

impl Index<GammaSection> for GammaSlider {
    type Output = SectionNode<GammaSlider>;

    fn index(&self, section: GammaSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for GammaSlider {
    type ChildKey = GammaSection;
    type Child = SectionNode<GammaSlider>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = ColorTemperatureInput<'parent>;
    type Message = ColorTemperatureIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = GammaSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<ColorTemperatureGroup> for GammaSlider {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, input: ColorTemperatureInput<'_>, _clock: Clock) -> Presence {
        gamma_presence(&input.readings.gamma)
    }

    fn node_glyph(&self) -> IconGlyph {
        self.setting.glyph().into()
    }

    fn icon<'node>(
        &'node self,
        input: ColorTemperatureInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, ColorTemperatureIndicatorMessage> {
        let slider = &input.readings[self.setting];
        status_glyph(
            slider.effective_icon(),
            slider.shown_status_look(config),
            config.theme.font.icon_size_px,
        )
    }

    fn value<'node>(
        &'node self,
        input: ColorTemperatureInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, ColorTemperatureIndicatorMessage> {
        ControlledValue::Uncontrolled(
            input.readings[self.setting]
                .menu_view(config)
                .map(self.changed()),
        )
    }

    fn pinned_view<'node>(
        &'node self,
        input: ColorTemperatureInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, ColorTemperatureIndicatorMessage> {
        let slider = &input.readings[self.setting];
        slider
            .view(
                config,
                SliderShownIndicator {
                    face: slider.indicator_face(config),
                    readout: slider.indicator_readout(config.calendar.locale),
                },
            )
            .map(self.changed())
    }

    fn gestures<'node>(
        &'node self,
        input: ColorTemperatureInput<'node>,
        config: &'node Config,
    ) -> NodeGestures<'node, ColorTemperatureIndicatorMessage> {
        self.press_states.offered(self, input, config)
    }

    fn press_actions(&self) -> Vec<PressAction> {
        self.press_states.press_actions()
    }
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub(super) fn as_kelvin(value: f32) -> u16 {
    value.round() as u16
}

pub(super) fn warmth_slider() -> SliderControl {
    SliderControl::new(
        GammaSetting::Warmth.title(),
        WARMTH_RANGE,
        GammaSetting::Warmth.glyph(),
    )
    .scroll_step(WARMTH_STEP)
    .slider_step(WARMTH_STEP)
    .readout(|value, _| format!("{}K", as_kelvin(value)))
    .label_with_gauge(|value, _| Some(format!("{}K", as_kelvin(value))))
}
