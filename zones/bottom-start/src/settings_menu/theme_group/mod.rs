use std::{
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{
    popovers::{MenuItem, MenuRowLayout},
    theming::text_color,
};
use iced::{Element, Task};
use sottomano_panel_nodes::{
    group_indicators::{
        indicator_controls::IndicatorPinning,
        node_tree::{
            CardOffer, ChildEvent, ChildNodes, DrawPlacement, GroupHeadline, GroupState,
            HeadlineValue, IndicatorNode, KeyedChildEvent, NodeAction, NodeGestures,
            NodeStateMessage, panel_node::PanelNode,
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
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupKey, NodeName},
};
use sottomano_system_readings::screen_brightness_color::solar_switch_schedule::ColorMode;
use sottomano_toml_config::Config;

use self::shell_theme_indicator::{ShellThemeIndicator, ThemePressed};

mod shell_theme_indicator;

#[derive(Debug, Clone)]
pub enum ThemeGroupMessage {
    StoredLoaded(StoredTheme),
    Selected(ShellTheme),
    Indicator(KeyedChildEvent<ShellTheme, ThemePressed>),
    State(NodeStateMessage),
}

#[derive(Clone, Copy)]
pub struct ThemeGroupFromParent {
    pub scheme: ColorMode,
    pub overrides: ShellOverrides,
}

#[derive(Clone, Copy)]
pub struct ShellThemeInput {
    pub selected: ShellTheme,
    pub scheme: ColorMode,
    pub overrides: ShellOverrides,
}

pub struct ThemeGroup {
    pub selected: ShellTheme,
    pub indicators: ChildNodes<ThemeGroup>,
    pub state: GroupState,
}

impl Default for ThemeGroup {
    fn default() -> Self {
        let state = GroupState::from(IndicatorGroupKey::sole(IndicatorGroupFamily::Theme));
        let mut indicators = SHELL_THEMES
            .into_iter()
            .fold(ChildNodes::default(), |indicators, theme| {
                indicators.quiet(&state, theme, ShellThemeIndicator::from(theme))
            });
        indicators.entries.values_mut().for_each(|entry| {
            entry.state_mut().indicator_mut().pinning = IndicatorPinning::Unpinnable;
        });
        Self {
            selected: ShellTheme::default(),
            indicators,
            state,
        }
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
        &self.indicators[key]
    }
}

impl PanelNode for ThemeGroup {
    type ChildKey = ShellTheme;
    type Child = dyn IndicatorNode<ThemeGroup>;
    type ChildMessage = ThemePressed;
    type ChildInput<'parent> = ShellThemeInput;
    type Message = ThemeGroupMessage;

    fn child_keys(&self) -> impl Iterator<Item = ShellTheme> {
        self.indicators.entries.keys().copied()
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

    const fn input(&self, from_parent: ThemeGroupFromParent) -> ShellThemeInput {
        ShellThemeInput {
            selected: self.selected,
            scheme: from_parent.scheme,
            overrides: from_parent.overrides,
        }
    }

    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
        from_parent: ThemeGroupFromParent,
    ) -> Vec<MenuItem<'node, ThemeGroupMessage>> {
        self.indicators
            .menu_rows(self.input(from_parent), &self.state, config, clock, layout)
    }

    #[must_use]
    pub fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        from_parent: ThemeGroupFromParent,
    ) -> Element<'node, ThemeGroupMessage> {
        self.indicators.group_view(
            GroupHeadline {
                title: self.to_string(),
                icon: IconGlyph::from(Phosphor::Palette(Weight::Regular))
                    .view(config.theme.font.icon_size_px, text_color),
                value: HeadlineValue::Absent,
                gestures: NodeGestures::default(),
            },
            self.input(from_parent),
            &self.state,
            config,
            clock,
            placement,
        )
    }

    #[must_use]
    pub fn card(
        &self,
        row: &NodeName,
        config: &Config,
        clock: Clock,
        from_parent: ThemeGroupFromParent,
    ) -> CardOffer {
        self.indicators
            .named_card(row, self.input(from_parent), config, clock)
    }

    pub fn update(&mut self, message: ThemeGroupMessage) -> NodeAction<ThemeGroupMessage> {
        match message {
            ThemeGroupMessage::StoredLoaded(stored_theme) => {
                NodeAction::Shell(ShellRequest::AdoptStoredTheme(stored_theme))
            }
            ThemeGroupMessage::Selected(theme) => {
                self.selected = theme;
                NodeAction::None
            }
            ThemeGroupMessage::Indicator(KeyedChildEvent { key, event }) => match event {
                ChildEvent::Node(ThemePressed) => {
                    NodeAction::Shell(ShellRequest::ChooseShellTheme(key))
                }
                ChildEvent::State(message) => {
                    self.indicators
                        .child_state_changed(key, message, &self.state)
                }
            },
            ThemeGroupMessage::State(message) => {
                self.indicators.state_changed(message, &mut self.state)
            }
        }
    }
}
