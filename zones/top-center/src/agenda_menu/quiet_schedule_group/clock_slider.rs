use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::{Index, IndexMut, RangeInclusive},
    rc::Rc,
};

use chrono::{NaiveTime, TimeDelta, Timelike};
use corredo::{
    popovers::ControlledValue,
    press_actions::{MouseGesture, PressAction},
};
use iced::Element;
use sottomano_panel_nodes::{
    group_indicators::{
        node_tree::{
            ChildState, GestureResponse, IndicatorNode, NodeGestures, PressStates, SectionNode,
            panel_node::PanelNode,
            press_states::{PressNode, PressOffer},
        },
        slider_control::{
            ControlMessage, SLIDER_READOUT_TITLE, SliderControl, SliderShownIndicator,
        },
    },
    idle_chain::idle_notify_ladder::{IdleTimeout, MAX_POSITION, position, timeout_at},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
        weather_icons::WeatherIcon,
    },
    localized_text::localized_durations::duration_text,
    shell_theme::engaged_looks::status_glyph,
};
use sottomano_toml_config::Config;

use super::{
    QuietIndicatorMessage, QuietScheduleGroup, QuietScheduleInput,
    sqlite_quiet_hours::ScreenOffWhileQuiet,
};

const MINUTES_PER_DAY: f32 = 24.0 * 60.0;
const CLOCK_STEP_MINUTES: f32 = 15.0;
const CLOCK_MINUTES: RangeInclusive<f32> = 0.0..=(MINUTES_PER_DAY - CLOCK_STEP_MINUTES);

fn new_clock_slider(slider: QuietSlider) -> SliderControl {
    SliderControl::new(slider.title(), CLOCK_MINUTES, slider.glyph())
        .scroll_step(CLOCK_STEP_MINUTES)
        .slider_step(CLOCK_STEP_MINUTES)
        .readout(|minutes, _| clock_text(clock_at(minutes)))
        .label(|minutes, _| Some(clock_text(clock_at(minutes))))
}

#[allow(clippy::cast_precision_loss)]
pub(super) fn clock_minutes(time: NaiveTime) -> f32 {
    (time.hour() * 60 + time.minute()) as f32
}

#[allow(clippy::cast_possible_truncation)]
pub(super) fn clock_at(minutes: f32) -> NaiveTime {
    NaiveTime::MIN + TimeDelta::minutes(minutes.round().max(0.0) as i64)
}

fn clock_text(time: NaiveTime) -> String {
    time.format("%H:%M").to_string()
}

pub(super) fn screen_off_at(slider_position: f32) -> ScreenOffWhileQuiet {
    match timeout_at(slider_position) {
        IdleTimeout::After(timeout) => ScreenOffWhileQuiet::After(timeout),
        IdleTimeout::Never => ScreenOffWhileQuiet::FollowsIdleTimer,
    }
}

pub(super) fn screen_off_position(screen_off: ScreenOffWhileQuiet) -> f32 {
    match screen_off {
        ScreenOffWhileQuiet::After(timeout) => position(IdleTimeout::After(timeout)),
        ScreenOffWhileQuiet::FollowsIdleTimer => position(IdleTimeout::Never),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuietSlider {
    Start,
    End,
    ScreenOff,
}

impl QuietSlider {
    const fn title(self) -> &'static str {
        match self {
            QuietSlider::Start => "Quiet from",
            QuietSlider::End => "Quiet until",
            QuietSlider::ScreenOff => "Screen off while quiet",
        }
    }

    const fn glyph(self) -> IconGlyph {
        match self {
            QuietSlider::Start => IconGlyph::WeatherIcon(WeatherIcon::Sunset),
            QuietSlider::End => IconGlyph::WeatherIcon(WeatherIcon::Sunrise),
            QuietSlider::ScreenOff => IconGlyph::Phosphor(Phosphor::Monitor(Weight::Regular)),
        }
    }
}

pub struct QuietSliders {
    pub quiet_from: SliderControl,
    pub quiet_until: SliderControl,
    pub screen_off: SliderControl,
}

impl Default for QuietSliders {
    fn default() -> Self {
        Self {
            quiet_from: new_clock_slider(QuietSlider::Start),
            quiet_until: new_clock_slider(QuietSlider::End),
            screen_off: SliderControl::new(
                QuietSlider::ScreenOff.title(),
                0.0..=MAX_POSITION,
                QuietSlider::ScreenOff.glyph(),
            )
            .readout(|value, locale| match timeout_at(value) {
                IdleTimeout::After(offset) => format!("+{}", duration_text(offset, locale)),
                IdleTimeout::Never => "∞".to_owned(),
            })
            .label(|value, locale| match timeout_at(value) {
                IdleTimeout::After(offset) => Some(format!("+{}", duration_text(offset, locale))),
                IdleTimeout::Never => None,
            }),
        }
    }
}

impl Index<QuietSlider> for QuietSliders {
    type Output = SliderControl;

    fn index(&self, slider: QuietSlider) -> &SliderControl {
        match slider {
            QuietSlider::Start => &self.quiet_from,
            QuietSlider::End => &self.quiet_until,
            QuietSlider::ScreenOff => &self.screen_off,
        }
    }
}

impl IndexMut<QuietSlider> for QuietSliders {
    fn index_mut(&mut self, slider: QuietSlider) -> &mut SliderControl {
        match slider {
            QuietSlider::Start => &mut self.quiet_from,
            QuietSlider::End => &mut self.quiet_until,
            QuietSlider::ScreenOff => &mut self.screen_off,
        }
    }
}

pub struct ScheduleSlider {
    pub state: ChildState,
    pub slider: QuietSlider,
    pub sections: BTreeMap<ScheduleSliderSection, SectionNode<ScheduleSlider>>,
    pub press_states: PressStates<ScheduleSlider, ()>,
}

impl ScheduleSlider {
    fn changed(&self) -> impl Fn(ControlMessage) -> QuietIndicatorMessage + 'static {
        let slider = self.slider;
        move |control| QuietIndicatorMessage::SliderChanged { slider, control }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ScheduleSliderSection {
    Readout,
}

impl From<QuietSlider> for ScheduleSlider {
    fn from(slider: QuietSlider) -> Self {
        Self {
            state: ChildState::default(),
            slider,
            sections: BTreeMap::from([(
                ScheduleSliderSection::Readout,
                SectionNode::<ScheduleSlider>::listed(
                    SLIDER_READOUT_TITLE,
                    |node, input, config, clock| {
                        input.sliders[node.slider].readout_section(config, clock)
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
                        respond: |node: &ScheduleSlider, (), _input, _config| {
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

impl Display for ScheduleSlider {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.slider.title())
    }
}

impl Index<ScheduleSliderSection> for ScheduleSlider {
    type Output = SectionNode<ScheduleSlider>;

    fn index(&self, section: ScheduleSliderSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for ScheduleSlider {
    type ChildKey = ScheduleSliderSection;
    type Child = SectionNode<ScheduleSlider>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = QuietScheduleInput<'parent>;
    type Message = QuietIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = ScheduleSliderSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<QuietScheduleGroup> for ScheduleSlider {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn node_glyph(&self) -> IconGlyph {
        self.slider.glyph()
    }

    fn icon<'node>(
        &'node self,
        input: QuietScheduleInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, QuietIndicatorMessage> {
        let slider = &input.sliders[self.slider];
        status_glyph(
            slider.effective_icon(),
            slider.shown_status_look(config),
            config.theme.font.icon_size_px,
        )
    }

    fn value<'node>(
        &'node self,
        input: QuietScheduleInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, QuietIndicatorMessage> {
        ControlledValue::Uncontrolled(
            input.sliders[self.slider]
                .menu_view(config)
                .map(self.changed()),
        )
    }

    fn pinned_view<'node>(
        &'node self,
        input: QuietScheduleInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, QuietIndicatorMessage> {
        let slider = &input.sliders[self.slider];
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
        input: QuietScheduleInput<'node>,
        config: &'node Config,
    ) -> NodeGestures<'node, QuietIndicatorMessage> {
        self.press_states.offered(self, input, config)
    }

    fn press_actions(&self) -> Vec<PressAction> {
        self.press_states.press_actions()
    }
}
