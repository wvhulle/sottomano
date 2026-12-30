use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{
    popovers::ControlledValue,
    press_actions::{MouseGesture, PressAction},
    value_controls::{TogglePosition, radio_mark},
};
use iced::Element;
use sottomano_panel_nodes::group_indicators::node_tree::{
    ChildState, GestureResponse, IndicatorNode, NodeGestures, Presence, PressNode, PressOffer,
    PressStates, SectionNode, panel_node::PanelNode,
};
use sottomano_shell_themes::{shell_themes::ShellTheme, theme_overrides::ChangedSetting};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::icon_glyph::IconGlyph,
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    shell_theme::{
        engaged_looks::status_glyph,
        status_look::{Activity, StatusLook},
        themed_text::secondary_panel_text,
    },
};
use sottomano_toml_config::Config;

use super::{ShellThemeInput, ThemeGroup};

const LOOK_RESOLUTION_NOTE: &str = "Colours come from the config file and follow dark or light \
                                    mode. The theme sets the look for the current mode. Changes \
                                    made in the other settings groups apply on top until a theme \
                                    is picked.";

const CHANGED_SETTINGS_TITLE: &str = "Changed settings";

#[derive(Debug, Clone, Copy)]
pub struct ThemePressed;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ThemePressState {
    Unselected,
    UnselectedWithChanges,
    SelectedWithChanges,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ShellThemeSection {
    Description,
    ChangedSettings,
    LookResolution,
}

pub struct ShellThemeIndicator {
    pub state: ChildState,
    pub theme: ShellTheme,
    pub sections: BTreeMap<ShellThemeSection, SectionNode<ShellThemeIndicator>>,
    pub press_states: PressStates<ShellThemeIndicator, ThemePressState>,
}

impl ShellThemeInput {
    fn changed_settings(self) -> Vec<ChangedSetting> {
        self.overrides
            .changed_settings(self.selected.appearance(self.scheme))
    }
}

fn changed_settings_section(input: ShellThemeInput) -> Section {
    Section::shell_table(
        CHANGED_SETTINGS_TITLE,
        dictionary_table(input.changed_settings().into_iter().map(|changed| {
            LabeledValue::new(
                changed.setting,
                format!("{} (theme {})", changed.yours, changed.theme),
            )
        })),
    )
}

impl From<ShellTheme> for ShellThemeIndicator {
    fn from(theme: ShellTheme) -> Self {
        let press = |does| {
            vec![PressNode {
                gesture: MouseGesture::LeftClick,
                does,
                respond: |_node: &ShellThemeIndicator, _state, _input, _config| {
                    GestureResponse::Sends(ThemePressed)
                },
            }]
        };
        Self {
            state: ChildState::default(),
            theme,
            sections: BTreeMap::from([
                (
                    ShellThemeSection::Description,
                    SectionNode::<ShellThemeIndicator>::listed(
                        "Description",
                        |node, _input, _config, _clock| {
                            Section::note("Description", node.theme.description())
                        },
                    ),
                ),
                (
                    ShellThemeSection::ChangedSettings,
                    SectionNode {
                        title: CHANGED_SETTINGS_TITLE,
                        presence: |node, input| match node.press_state(input) {
                            PressOffer::Offered(ThemePressState::SelectedWithChanges) => {
                                Presence::Listed
                            }
                            PressOffer::Offered(
                                ThemePressState::Unselected
                                | ThemePressState::UnselectedWithChanges,
                            )
                            | PressOffer::Unoffered => Presence::Unlisted,
                        },
                        draw: |_node, input, _config, _clock| changed_settings_section(input),
                    },
                ),
                (
                    ShellThemeSection::LookResolution,
                    SectionNode::<ShellThemeIndicator>::listed(
                        "How the look is decided",
                        |_node, _input, _config, _clock| {
                            Section::note("How the look is decided", LOOK_RESOLUTION_NOTE)
                        },
                    ),
                ),
            ]),
            press_states: PressStates {
                current: |node: &ShellThemeIndicator, input| node.press_state(input),
                presses: BTreeMap::from([
                    (ThemePressState::Unselected, press("switch to this theme")),
                    (
                        ThemePressState::UnselectedWithChanges,
                        press("switch to this theme and discard your changed settings"),
                    ),
                    (
                        ThemePressState::SelectedWithChanges,
                        press("discard your changed settings"),
                    ),
                ]),
            },
        }
    }
}

impl ShellThemeIndicator {
    fn press_state(&self, input: ShellThemeInput) -> PressOffer<ThemePressState> {
        let unchanged = input.changed_settings().is_empty();
        if self.theme == input.selected {
            if unchanged {
                PressOffer::Unoffered
            } else {
                PressOffer::Offered(ThemePressState::SelectedWithChanges)
            }
        } else if unchanged {
            PressOffer::Offered(ThemePressState::Unselected)
        } else {
            PressOffer::Offered(ThemePressState::UnselectedWithChanges)
        }
    }

    fn glyph_with_look<'node>(
        &self,
        look: StatusLook,
        config: &Config,
    ) -> Element<'node, ThemePressed> {
        status_glyph(
            self.theme.icon().into(),
            look,
            config.theme.font.icon_size_px,
        )
    }
}

impl Display for ShellThemeIndicator {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.theme.name())
    }
}

impl Index<ShellThemeSection> for ShellThemeIndicator {
    type Output = SectionNode<ShellThemeIndicator>;

    fn index(&self, section: ShellThemeSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for ShellThemeIndicator {
    type ChildKey = ShellThemeSection;
    type Child = SectionNode<ShellThemeIndicator>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = ShellThemeInput;
    type Message = ThemePressed;

    fn child_keys(&self) -> impl Iterator<Item = ShellThemeSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<ThemeGroup> for ShellThemeIndicator {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn node_glyph(&self) -> IconGlyph {
        self.theme.icon().into()
    }

    fn icon<'node>(
        &'node self,
        _input: ShellThemeInput,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, ThemePressed> {
        self.glyph_with_look(StatusLook::default(), config)
    }

    fn value<'node>(
        &'node self,
        input: ShellThemeInput,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, ThemePressed> {
        let radio = |position| {
            radio_mark(position, config.theme.line_widths.outlines_and_dividers)
                .size(config.theme.font.icon_size_px)
                .into()
        };
        if self.theme != input.selected {
            return ControlledValue::Uncontrolled(radio(TogglePosition::Off));
        }
        match input.changed_settings().len() {
            0 => ControlledValue::Uncontrolled(radio(TogglePosition::On)),
            changed_count => ControlledValue::Controlled {
                reading: secondary_panel_text(
                    &config.theme.font,
                    format!("{changed_count} changed"),
                )
                .into(),
                control: radio(TogglePosition::On),
            },
        }
    }

    fn pinned_view<'node>(
        &'node self,
        input: ShellThemeInput,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, ThemePressed> {
        let activity = if self.theme == input.selected {
            StatusLook::default().activity
        } else {
            Activity::Off
        };
        self.glyph_with_look(
            StatusLook {
                activity,
                ..StatusLook::default()
            },
            config,
        )
    }

    fn gestures<'node>(
        &'node self,
        input: ShellThemeInput,
        config: &'node Config,
    ) -> NodeGestures<'node, ThemePressed> {
        self.press_states.offered(self, input, config)
    }

    fn press_actions(&self) -> Vec<PressAction> {
        self.press_states.press_actions()
    }
}
