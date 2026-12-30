use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::{Index, IndexMut},
    rc::Rc,
};

use chrono::TimeDelta;
use corredo::{
    popovers::ControlledValue,
    press_actions::{MouseGesture, PressAction},
};
use iced::Element;
use sottomano_panel_nodes::group_indicators::{
    node_tree::{
        ChildState, GestureResponse, IndicatorNode, NodeGestures, Presence, PressStates,
        SectionNode,
        panel_node::PanelNode,
        press_states::{PressNode, PressOffer},
    },
    slider_control::{ControlMessage, SLIDER_READOUT_TITLE, SliderControl, SliderShownIndicator},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{icon_glyph::IconGlyph, weather_icons::WeatherIcon},
    localized_text::localized_durations::signed_duration_text,
    shell_theme::engaged_looks::status_glyph,
};
use sottomano_system_readings::screen_brightness_color::solar_switch_schedule::ColorMode;
use sottomano_toml_config::Config;

use super::{
    DarkModeGroup, DarkModeIndicatorMessage, DarkModeInput, OFFSET_MINUTES, OFFSET_STEP_MINUTES,
};

fn new_offset_slider(edge: ColorMode) -> SliderControl {
    SliderControl::new(offset_title(edge), OFFSET_MINUTES, offset_glyph(edge))
        .scroll_step(OFFSET_STEP_MINUTES)
        .slider_step(OFFSET_STEP_MINUTES)
        .readout(|minutes, locale| signed_duration_text(minutes_to_time_delta(minutes), locale))
}

pub(super) fn minutes_to_time_delta(minutes: f32) -> TimeDelta {
    TimeDelta::minutes(minutes.round() as i64)
}

pub(super) fn time_delta_to_minutes(offset: TimeDelta) -> f32 {
    offset.num_minutes() as f32
}

const fn offset_title(edge: ColorMode) -> &'static str {
    match edge {
        ColorMode::Light => "Sunrise offset",
        ColorMode::Dark => "Sunset offset",
    }
}

const fn offset_glyph(edge: ColorMode) -> WeatherIcon {
    match edge {
        ColorMode::Light => WeatherIcon::Sunrise,
        ColorMode::Dark => WeatherIcon::Sunset,
    }
}

pub struct OffsetSliders {
    pub sunrise: SliderControl,
    pub sunset: SliderControl,
}

impl Default for OffsetSliders {
    fn default() -> Self {
        Self {
            sunrise: new_offset_slider(ColorMode::Light),
            sunset: new_offset_slider(ColorMode::Dark),
        }
    }
}

impl Index<ColorMode> for OffsetSliders {
    type Output = SliderControl;

    fn index(&self, edge: ColorMode) -> &SliderControl {
        match edge {
            ColorMode::Light => &self.sunrise,
            ColorMode::Dark => &self.sunset,
        }
    }
}

impl IndexMut<ColorMode> for OffsetSliders {
    fn index_mut(&mut self, edge: ColorMode) -> &mut SliderControl {
        match edge {
            ColorMode::Light => &mut self.sunrise,
            ColorMode::Dark => &mut self.sunset,
        }
    }
}

pub struct OffsetSlider {
    pub state: ChildState,
    pub edge: ColorMode,
    pub sections: BTreeMap<OffsetSection, SectionNode<OffsetSlider>>,
    pub press_states: PressStates<OffsetSlider, ()>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OffsetSection {
    Readout,
}

impl From<ColorMode> for OffsetSlider {
    fn from(edge: ColorMode) -> Self {
        Self {
            state: ChildState::default(),
            edge,
            sections: BTreeMap::from([(
                OffsetSection::Readout,
                SectionNode::<OffsetSlider>::listed(
                    SLIDER_READOUT_TITLE,
                    |node, input, config, clock| {
                        input.readings.offsets[node.edge].readout_section(config, clock)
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
                        respond: |node: &OffsetSlider, (), _input, _config| {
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

impl OffsetSlider {
    fn changed(&self) -> impl Fn(ControlMessage) -> DarkModeIndicatorMessage + 'static {
        let edge = self.edge;
        move |control| DarkModeIndicatorMessage::OffsetControlled { edge, control }
    }
}

impl Display for OffsetSlider {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(offset_title(self.edge))
    }
}

impl Index<OffsetSection> for OffsetSlider {
    type Output = SectionNode<OffsetSlider>;

    fn index(&self, section: OffsetSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for OffsetSlider {
    type ChildKey = OffsetSection;
    type Child = SectionNode<OffsetSlider>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = DarkModeInput<'parent>;
    type Message = DarkModeIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = OffsetSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<DarkModeGroup> for OffsetSlider {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, input: DarkModeInput<'_>, _clock: Clock) -> Presence {
        input.readings.schedule_presence()
    }

    fn node_glyph(&self) -> IconGlyph {
        offset_glyph(self.edge).into()
    }

    fn icon<'node>(
        &'node self,
        input: DarkModeInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, DarkModeIndicatorMessage> {
        let slider = &input.readings.offsets[self.edge];
        status_glyph(
            slider.effective_icon(),
            slider.shown_status_look(config),
            config.theme.font.icon_size_px,
        )
    }

    fn value<'node>(
        &'node self,
        input: DarkModeInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, DarkModeIndicatorMessage> {
        ControlledValue::Uncontrolled(
            input.readings.offsets[self.edge]
                .menu_view(config)
                .map(self.changed()),
        )
    }

    fn pinned_view<'node>(
        &'node self,
        input: DarkModeInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, DarkModeIndicatorMessage> {
        let slider = &input.readings.offsets[self.edge];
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
        input: DarkModeInput<'node>,
        config: &'node Config,
    ) -> NodeGestures<'node, DarkModeIndicatorMessage> {
        self.press_states.offered(self, input, config)
    }

    fn press_actions(&self) -> Vec<PressAction> {
        self.press_states.press_actions()
    }
}
