use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{
    popovers::ControlledValue,
    press_actions::{MouseGesture, PressAction},
};
use iced::Element;
use sottomano_shell_themes::{shell_themes::ShellTheme, theme_overrides::ThemeSetting};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{icon_glyph::IconGlyph, phosphor::Phosphor},
    shell_theme::{engaged_looks::status_glyph, status_look::StatusLook},
};
use sottomano_toml_config::Config;

use super::{
    ORIGIN_TITLE, SettingMessage, SettingOrigin, SettingPresence, SettingSection, ThemeDeviation,
    with_theme_reset,
};
use crate::group_indicators::{
    node_tree::{
        ChildState, GestureResponse, IndicatorNode, NodeGestures, PowerGlyph, Presence, PressNode,
        PressOffer, PressStates, SectionNode, panel_node::PanelNode,
    },
    toggle_control::{SwitchPosition, SwitchPresses},
};

#[derive(Clone, Copy)]
pub struct SwitchReading {
    pub position: SwitchPosition,
    pub origin: SettingOrigin<SwitchPosition>,
}

impl From<SwitchPosition> for SwitchReading {
    fn from(position: SwitchPosition) -> Self {
        Self {
            position,
            origin: SettingOrigin::Unthemed,
        }
    }
}

impl SwitchReading {
    pub fn themed<Setting: Copy + Into<SwitchPosition>>(
        theme: ShellTheme,
        setting: ThemeSetting<Setting>,
        theme_value: Setting,
    ) -> Self {
        Self {
            position: setting.resolved(theme_value).into(),
            origin: SettingOrigin::themed(theme, setting, theme_value.into()),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct SwitchPressState {
    pub position: SwitchPosition,
    pub deviation: ThemeDeviation,
}

impl From<SwitchReading> for SwitchPressState {
    fn from(reading: SwitchReading) -> Self {
        Self {
            position: reading.position,
            deviation: ThemeDeviation::from(&reading.origin),
        }
    }
}

pub struct SettingSwitch<Group: PanelNode<ChildMessage = SettingMessage> + 'static> {
    pub state: ChildState,
    pub title: &'static str,
    pub glyph: fn(SwitchPosition) -> Phosphor,
    pub presence: SettingPresence<Group>,
    pub reading: for<'node> fn(Group::ChildInput<'node>) -> SwitchReading,
    pub sections: BTreeMap<SettingSection, SectionNode<SettingSwitch<Group>>>,
    pub press_states: PressStates<SettingSwitch<Group>, SwitchPressState>,
}

impl<Group: PanelNode<ChildMessage = SettingMessage> + 'static> SettingSwitch<Group> {
    pub fn new(
        title: &'static str,
        glyph: fn(SwitchPosition) -> Phosphor,
        presses: SwitchPresses,
        reading: for<'node> fn(Group::ChildInput<'node>) -> SwitchReading,
    ) -> Self {
        let pressed_at = |position, does| {
            let state = SwitchPressState {
                position,
                deviation: ThemeDeviation::Unchanged,
            };
            let press = PressNode {
                gesture: MouseGesture::LeftClick,
                does,
                respond: |_node: &SettingSwitch<Group>,
                          state: SwitchPressState,
                          _input,
                          _config| {
                    GestureResponse::Switches {
                        position: state.position,
                        message: SettingMessage::Pressed,
                    }
                },
            };
            (state, vec![press])
        };
        Self {
            state: ChildState::default(),
            title,
            glyph,
            presence: |_input| Presence::Listed,
            reading,
            sections: BTreeMap::new(),
            press_states: PressStates {
                current: |node: &SettingSwitch<Group>, input| {
                    PressOffer::Offered((node.reading)(input).into())
                },
                presses: BTreeMap::from([
                    pressed_at(SwitchPosition::Off, presses.turning_on),
                    pressed_at(SwitchPosition::On, presses.turning_off),
                ]),
            },
        }
    }

    #[must_use]
    pub fn resettable(mut self) -> Self {
        let overridden: Vec<_> = self
            .press_states
            .presses
            .iter()
            .map(|(state, presses)| {
                (
                    SwitchPressState {
                        deviation: ThemeDeviation::Overridden,
                        ..*state
                    },
                    with_theme_reset(presses),
                )
            })
            .collect();
        self.press_states.presses.extend(overridden);
        self.sections.insert(
            SettingSection::Origin,
            SectionNode::listed(
                ORIGIN_TITLE,
                |node: &SettingSwitch<Group>, input, _config, _clock| {
                    (node.reading)(input)
                        .origin
                        .section(|theme_position| match theme_position {
                            SwitchPosition::On => "on".to_owned(),
                            SwitchPosition::Off => "off".to_owned(),
                        })
                },
            ),
        );
        self
    }

    #[must_use]
    pub fn failing(mut self, write_failure: SectionNode<SettingSwitch<Group>>) -> Self {
        self.sections
            .insert(SettingSection::WriteFailure, write_failure);
        self
    }

    #[must_use]
    pub fn present_when(self, presence: SettingPresence<Group>) -> Self {
        Self { presence, ..self }
    }
}

impl<Group: PanelNode<ChildMessage = SettingMessage> + 'static> Display for SettingSwitch<Group> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.title)
    }
}

impl<Group: PanelNode<ChildMessage = SettingMessage> + 'static> Index<SettingSection>
    for SettingSwitch<Group>
{
    type Output = SectionNode<SettingSwitch<Group>>;

    fn index(&self, section: SettingSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl<Group: PanelNode<ChildMessage = SettingMessage> + 'static> PanelNode for SettingSwitch<Group> {
    type ChildKey = SettingSection;
    type Child = SectionNode<SettingSwitch<Group>>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = Group::ChildInput<'parent>;
    type Message = SettingMessage;

    fn child_keys(&self) -> impl Iterator<Item = SettingSection> {
        self.sections.keys().copied()
    }
}

impl<Group: PanelNode<ChildMessage = SettingMessage> + 'static> IndicatorNode<Group>
    for SettingSwitch<Group>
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
        (self.glyph)(SwitchPosition::On).into()
    }

    fn icon<'node>(
        &'node self,
        input: Group::ChildInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, SettingMessage> {
        let position = (self.reading)(input).position;
        status_glyph(
            (self.glyph)(position).into(),
            StatusLook::from(position),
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
            PowerGlyph::Switch((self.reading)(input).position).view(config),
        )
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
