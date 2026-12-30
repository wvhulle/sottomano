use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
    rc::Rc,
};

use corredo::{
    popovers::ControlledValue,
    press_actions::{MouseGesture, PressAction},
};
use iced::Element;
use sottomano_surfaces::{
    background_runtime::clock::Clock, glyph_icons::icon_glyph::IconGlyph,
    shell_theme::engaged_looks::status_glyph,
};
use sottomano_toml_config::Config;

use super::{
    ORIGIN_TITLE, SettingMessage, SettingOrigin, SettingPresence, SettingSection, ThemeDeviation,
    with_theme_reset,
};
use crate::group_indicators::{
    node_tree::{
        ChildState, GestureResponse, IndicatorNode, NodeGestures, Presence, PressNode, PressOffer,
        PressStates, SectionNode, panel_node::PanelNode,
    },
    slider_control::{ControlMessage, SLIDER_READOUT_TITLE, SliderControl, SliderShownIndicator},
};

#[derive(Clone, Copy)]
pub struct SliderReading<'node> {
    pub slider: &'node SliderControl,
    pub origin: SettingOrigin<f32>,
}

impl<'node> From<&'node SliderControl> for SliderReading<'node> {
    fn from(slider: &'node SliderControl) -> Self {
        Self {
            slider,
            origin: SettingOrigin::Unthemed,
        }
    }
}

pub type SliderSource<Group> = for<'node> fn(
    &'node SettingSlider<Group>,
    <Group as PanelNode>::ChildInput<'node>,
) -> SliderReading<'node>;

pub struct SettingSlider<Group: PanelNode<ChildMessage = SettingMessage> + 'static> {
    pub state: ChildState,
    pub title: &'static str,
    pub glyph: IconGlyph,
    pub presence: SettingPresence<Group>,
    pub reading: SliderSource<Group>,
    pub sections: BTreeMap<SettingSection, SectionNode<SettingSlider<Group>>>,
    pub press_states: PressStates<SettingSlider<Group>, ThemeDeviation>,
}

impl<Group: PanelNode<ChildMessage = SettingMessage> + 'static> SettingSlider<Group> {
    pub fn new(
        title: &'static str,
        default_slider: &SliderControl,
        reading: SliderSource<Group>,
    ) -> Self {
        let scrolls = PressNode {
            gesture: MouseGesture::Scroll,
            does: "change the value",
            respond: |_node: &SettingSlider<Group>, _deviation, _input, _config| {
                GestureResponse::Scrolls(Rc::new(|delta| {
                    SettingMessage::Controlled(ControlMessage::Scroll(delta))
                }))
            },
        };
        Self {
            state: ChildState::default(),
            title,
            glyph: default_slider.effective_icon(),
            presence: |_input| Presence::Listed,
            reading,
            sections: BTreeMap::from([(
                SettingSection::Readout,
                SectionNode::listed(
                    SLIDER_READOUT_TITLE,
                    |node: &SettingSlider<Group>, input, config, clock| {
                        (node.reading)(node, input)
                            .slider
                            .readout_section(config, clock)
                    },
                ),
            )]),
            press_states: PressStates {
                current: |node: &SettingSlider<Group>, input| {
                    PressOffer::Offered(ThemeDeviation::from(&(node.reading)(node, input).origin))
                },
                presses: BTreeMap::from([(ThemeDeviation::Unchanged, vec![scrolls])]),
            },
        }
    }

    #[must_use]
    pub fn resettable(mut self) -> Self {
        let overridden = with_theme_reset(&self.press_states.presses[&ThemeDeviation::Unchanged]);
        self.press_states
            .presses
            .insert(ThemeDeviation::Overridden, overridden);
        self.sections.insert(
            SettingSection::Origin,
            SectionNode::listed(
                ORIGIN_TITLE,
                |node: &SettingSlider<Group>, input, config, _clock| {
                    let SliderReading { slider, origin } = (node.reading)(node, input);
                    origin.section(|theme_value| {
                        (slider.readout)(theme_value, config.calendar.locale)
                    })
                },
            ),
        );
        self
    }

    #[must_use]
    pub fn failing(mut self, write_failure: SectionNode<SettingSlider<Group>>) -> Self {
        self.sections
            .insert(SettingSection::WriteFailure, write_failure);
        self
    }

    #[must_use]
    pub fn present_when(self, presence: SettingPresence<Group>) -> Self {
        Self { presence, ..self }
    }
}

impl<Group: PanelNode<ChildMessage = SettingMessage> + 'static> Display for SettingSlider<Group> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.title)
    }
}

impl<Group: PanelNode<ChildMessage = SettingMessage> + 'static> Index<SettingSection>
    for SettingSlider<Group>
{
    type Output = SectionNode<SettingSlider<Group>>;

    fn index(&self, section: SettingSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl<Group: PanelNode<ChildMessage = SettingMessage> + 'static> PanelNode for SettingSlider<Group> {
    type ChildKey = SettingSection;
    type Child = SectionNode<SettingSlider<Group>>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = Group::ChildInput<'parent>;
    type Message = SettingMessage;

    fn child_keys(&self) -> impl Iterator<Item = SettingSection> {
        self.sections.keys().copied()
    }
}

impl<Group: PanelNode<ChildMessage = SettingMessage> + 'static> IndicatorNode<Group>
    for SettingSlider<Group>
{
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, input: Group::ChildInput<'_>, _clock: Clock) -> Presence {
        (self.presence)(input)
    }

    fn node_glyph(&self) -> IconGlyph {
        self.glyph
    }

    fn icon<'node>(
        &'node self,
        input: Group::ChildInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, SettingMessage> {
        let slider = (self.reading)(self, input).slider;
        status_glyph(
            slider.effective_icon(),
            slider.shown_status_look(config),
            config.theme.font.icon_size_px,
        )
    }

    fn value<'node>(
        &'node self,
        input: Group::ChildInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, SettingMessage> {
        ControlledValue::Uncontrolled(
            (self.reading)(self, input)
                .slider
                .menu_view(config)
                .map(SettingMessage::Controlled),
        )
    }

    fn pinned_view<'node>(
        &'node self,
        input: Group::ChildInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, SettingMessage> {
        let slider = (self.reading)(self, input).slider;
        slider
            .view(
                config,
                SliderShownIndicator {
                    face: slider.indicator_face(config),
                    readout: slider.indicator_readout(config.calendar.locale),
                },
            )
            .map(SettingMessage::Controlled)
    }

    fn gestures<'node>(
        &'node self,
        input: Group::ChildInput<'node>,
        config: &'node Config,
    ) -> NodeGestures<'node, SettingMessage> {
        self.press_states.offered(self, input, config)
    }

    fn press_actions(&self) -> Vec<PressAction> {
        self.press_states.press_actions()
    }
}
