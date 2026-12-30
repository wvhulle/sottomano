use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{popovers::ControlledValue, press_actions::PressAction, theming::text_color};
use iced::Element;
use sottomano_panel_nodes::group_indicators::{
    node_tree::{
        ChildState, GestureResponse, IndicatorNode, NodeGestures, NodeValue, PowerGlyph,
        PressStates, SectionNode,
        panel_node::PanelNode,
        press_states::{PressOffer, SwitchPressTexts},
    },
    toggle_control::{SwitchPosition, ToggleableSource},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::hover_card_body::Section,
};
use sottomano_system_readings::{
    Source,
    screen_brightness_color::{
        solar_switch_schedule::ColorMode,
        umbra_dark_mode::{DarkMode, DarkModeSource},
    },
};
use sottomano_toml_config::Config;

use super::{DarkModeGroup, DarkModeIndicatorMessage, DarkModeInput};

const MODE_RESOLUTION_NOTE: &str = "Dark or light mode picks the colour palette from the config \
                                    file and the dark or light look of the selected theme.";

pub struct ColorModeSwitch {
    pub state: ChildState,
    pub sections: BTreeMap<ColorModeSection, SectionNode<ColorModeSwitch>>,
    pub press_states: PressStates<ColorModeSwitch, SwitchPosition>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ColorModeSection {
    Scheme,
    ModeResolution,
}

impl Default for ColorModeSwitch {
    fn default() -> Self {
        let press_text = |color_mode| DarkModeSource::press_action_text(&DarkMode { color_mode });
        Self {
            state: ChildState::default(),
            sections: BTreeMap::from([
                (
                    ColorModeSection::Scheme,
                    SectionNode::<ColorModeSwitch>::listed(
                        DarkModeSource::NAME,
                        |_node, input, _config, _clock| Section::from(&input.readings.color_mode),
                    ),
                ),
                (
                    ColorModeSection::ModeResolution,
                    SectionNode::<ColorModeSwitch>::listed(
                        "What the mode decides",
                        |_node, _input, _config, _clock| {
                            Section::note("What the mode decides", MODE_RESOLUTION_NOTE)
                        },
                    ),
                ),
            ]),
            press_states: PressStates::<ColorModeSwitch, SwitchPosition>::switched(
                |_node, input| match input.readings.color_mode.sample.get() {
                    Some(dark_mode) => {
                        PressOffer::Offered(DarkModeSource::switch_position(dark_mode))
                    }
                    None => PressOffer::Unoffered,
                },
                SwitchPressTexts {
                    turns_on: press_text(ColorMode::Light),
                    turns_off: press_text(ColorMode::Dark),
                },
                |_node, position, _input, _config| GestureResponse::Switches {
                    position,
                    message: DarkModeIndicatorMessage::ColorModePressed,
                },
            ),
        }
    }
}

impl Display for ColorModeSwitch {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(DarkModeSource::NAME)
    }
}

impl Index<ColorModeSection> for ColorModeSwitch {
    type Output = SectionNode<ColorModeSwitch>;

    fn index(&self, section: ColorModeSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for ColorModeSwitch {
    type ChildKey = ColorModeSection;
    type Child = SectionNode<ColorModeSwitch>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = DarkModeInput<'parent>;
    type Message = DarkModeIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = ColorModeSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<DarkModeGroup> for ColorModeSwitch {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::Moon(Weight::Regular).into()
    }

    fn icon<'node>(
        &'node self,
        input: DarkModeInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, DarkModeIndicatorMessage> {
        let glyph = match input
            .readings
            .color_mode
            .sample
            .get()
            .map(|dark_mode| dark_mode.color_mode)
        {
            Some(ColorMode::Light) => Phosphor::Sun(Weight::Regular).into(),
            Some(ColorMode::Dark) | None => self.node_glyph(),
        };
        glyph.view(config.theme.font.icon_size_px, text_color)
    }

    fn value<'node>(
        &'node self,
        input: DarkModeInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, DarkModeIndicatorMessage> {
        ControlledValue::Uncontrolled(
            NodeValue::from(&input.readings.color_mode.sample).view(config, |dark_mode| {
                PowerGlyph::Switch(DarkModeSource::switch_position(dark_mode)).view(config)
            }),
        )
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
