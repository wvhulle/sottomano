use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::theming::text_color;
use iced::{Subscription, Task};
use sottomano_panel_nodes::{
    group_indicators::{
        indicator_controls::IndicatorPinning,
        node_tree::{
            ChildEvent, DrawPlacement, GroupHeadline, GroupNode, GroupState, HeadlineValue,
            IndicatorNode, KeyedChildEvent, KeyedGroupMessage, NodeAction, NodeGestures,
            NodeStateMessage, group_state_changed, indicator_state_changed, panel_node::PanelNode,
        },
    },
    menu_update::ShellRequest,
};
use sottomano_shell_themes::{
    shell_themes::{SHELL_THEMES, ShellTheme},
    theme_overrides::ShellOverrides,
    theme_store::{self, StoredTheme},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    indicator_group_key::IndicatorGroupFamily,
    menu_handles::menu_group_keys::SettingsGroupKey,
};
use sottomano_system_readings::screen_brightness_color::solar_switch_schedule::ColorMode;
use sottomano_toml_config::Config;

use self::shell_theme_indicator::{ShellThemeIndicator, ThemePressed};
use crate::settings_menu::{SettingsInput, SettingsMenu, menu_routing::SettingsMenuMessage};

mod shell_theme_indicator;

#[derive(Debug, Clone)]
pub enum ThemeGroupMessage {
    StoredLoaded(StoredTheme),
    Selected(ShellTheme),
    Indicator(KeyedChildEvent<ShellTheme, ThemePressed>),
    State(NodeStateMessage),
}

#[derive(Clone, Copy)]
pub struct ShellThemeInput {
    pub selected: ShellTheme,
    pub scheme: ColorMode,
    pub overrides: ShellOverrides,
}

pub struct ThemeGroup {
    pub indicators: BTreeMap<ShellTheme, Box<dyn IndicatorNode<ThemeGroup>>>,
    pub state: GroupState,
}

impl Default for ThemeGroup {
    fn default() -> Self {
        let state = GroupState::default();
        let indicators = SHELL_THEMES
            .into_iter()
            .map(|theme| {
                let mut indicator: Box<dyn IndicatorNode<ThemeGroup>> =
                    Box::new(ShellThemeIndicator::from(theme));
                indicator.state_mut().indicator_mut().pinning = IndicatorPinning::Unpinnable;
                (theme, indicator)
            })
            .collect();
        Self { indicators, state }
    }
}

impl From<KeyedChildEvent<ShellTheme, ThemePressed>> for ThemeGroupMessage {
    fn from(event: KeyedChildEvent<ShellTheme, ThemePressed>) -> Self {
        ThemeGroupMessage::Indicator(event)
    }
}

impl From<NodeStateMessage> for ThemeGroupMessage {
    fn from(message: NodeStateMessage) -> Self {
        ThemeGroupMessage::State(message)
    }
}

impl Index<ShellTheme> for ThemeGroup {
    type Output = dyn IndicatorNode<ThemeGroup>;

    fn index(&self, key: ShellTheme) -> &Self::Output {
        self.indicators[&key].as_ref()
    }
}

impl PanelNode for ThemeGroup {
    type ChildKey = ShellTheme;
    type Child = dyn IndicatorNode<ThemeGroup>;
    type ChildMessage = ThemePressed;
    type ChildInput<'parent> = ShellThemeInput;
    type Message = ThemeGroupMessage;

    fn child_keys(&self) -> impl Iterator<Item = ShellTheme> {
        self.indicators.keys().copied()
    }
}

impl Display for ThemeGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::Theme.title())
    }
}

impl ThemeGroup {
    pub fn load() -> Task<ThemeGroupMessage> {
        Task::perform(theme_store::load(), ThemeGroupMessage::StoredLoaded)
    }
}

impl GroupNode for ThemeGroup {
    type Parent = SettingsMenu;

    fn group_state(&self) -> &GroupState {
        &self.state
    }

    fn child_input<'node>(&'node self, input: SettingsInput<'node>) -> ShellThemeInput {
        ShellThemeInput {
            selected: input.parent_state.shell_settings.theme,
            scheme: input.parent_state.scheme,
            overrides: input
                .parent_state
                .shell_settings
                .overrides(input.parent_state.menu_overrides),
        }
    }

    fn headline<'node>(
        &'node self,
        _input: SettingsInput<'node>,
        config: &'node Config,
        _clock: Clock,
        _placement: DrawPlacement,
    ) -> GroupHeadline<'node, Self::Message> {
        GroupHeadline {
            title: self.to_string(),
            icon: IconGlyph::from(Phosphor::Palette(Weight::Regular))
                .view(config.theme.font.icon_size_px, text_color),
            value: HeadlineValue::Absent,
            gestures: NodeGestures::default(),
        }
    }

    fn update(
        &mut self,
        group_key: &SettingsGroupKey,
        message: ThemeGroupMessage,
        _input: SettingsInput<'_>,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<ThemeGroupMessage> {
        match message {
            ThemeGroupMessage::StoredLoaded(stored_theme) => {
                NodeAction::Shell(ShellRequest::AdoptStoredTheme(stored_theme))
            }
            ThemeGroupMessage::Selected(_) => NodeAction::None,
            ThemeGroupMessage::Indicator(KeyedChildEvent { key, event }) => match event {
                ChildEvent::Node(ThemePressed) => {
                    NodeAction::Shell(ShellRequest::ChooseShellTheme(key))
                }
                ChildEvent::State(message) => indicator_state_changed(
                    &mut self.indicators,
                    key,
                    message,
                    group_key,
                    &self.state,
                ),
            },
            ThemeGroupMessage::State(message) => {
                group_state_changed(&mut self.indicators, message, group_key, &mut self.state)
            }
        }
    }

    fn subscription(
        &self,
        _input: SettingsInput<'_>,
        _config: &Config,
    ) -> Subscription<ThemeGroupMessage> {
        Subscription::none()
    }
}

impl From<KeyedGroupMessage<SettingsGroupKey, ThemeGroupMessage>> for SettingsMenuMessage {
    fn from(keyed: KeyedGroupMessage<SettingsGroupKey, ThemeGroupMessage>) -> Self {
        SettingsMenuMessage::Theme(keyed.message)
    }
}

impl TryFrom<SettingsMenuMessage> for ThemeGroupMessage {
    type Error = SettingsMenuMessage;

    fn try_from(message: SettingsMenuMessage) -> Result<Self, SettingsMenuMessage> {
        match message {
            SettingsMenuMessage::Theme(message) => Ok(message),
            other => Err(other),
        }
    }
}
