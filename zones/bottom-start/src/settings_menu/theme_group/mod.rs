mod shell_theme_indicator;

use corredo::{
    popovers::{MenuItem, MenuRowLayout},
    theming::text_color,
};
use iced::{Element, Task};
use sottomano_panel_nodes::{
    group_indicators::{
        indicator_controls::IndicatorPinning,
        node_tree::{
            CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage,
            PanelNode,
        },
    },
    menu_update::ShellRequest,
    setting_rows::pinned_view,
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
    hover_cards::hover_card_body::shown_hover_card::HoverCard,
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
};
use sottomano_system_readings::screen_brightness_color::solar_switch_schedule::ColorMode;
use sottomano_toml_config::Config;

use self::shell_theme_indicator::{ShellThemeFromParent, ShellThemeIndicator, ShellThemeMessage};
use crate::settings_menu::settings_group_header::{settings_group_header, settings_panel_strip};

#[derive(Debug, Clone)]
pub enum ThemeGroupMessage {
    Theme(ShellTheme, ShellThemeMessage),
    StoredLoaded(StoredTheme),
    Selected(ShellTheme),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for ThemeGroupMessage {
    fn from(message: NodeStateMessage) -> Self {
        ThemeGroupMessage::State(message)
    }
}

#[derive(Clone, Copy)]
pub struct ThemeGroupFromParent {
    pub scheme: ColorMode,
    pub overrides: ShellOverrides,
}

pub struct ThemeGroup {
    pub selected: ShellTheme,
    pub themes: Vec<ShellThemeIndicator>,
    pub state: GroupState,
}

impl Default for ThemeGroup {
    fn default() -> Self {
        let state = GroupState::from(IndicatorGroupIdentity::sole(IndicatorGroupFamily::Theme));
        Self {
            selected: ShellTheme::default(),
            themes: SHELL_THEMES
                .into_iter()
                .map(|theme| ShellThemeIndicator {
                    theme,
                    state: IndicatorState {
                        pinning: IndicatorPinning::Unpinnable,
                        ..IndicatorState::from(state.row_key(&NodeName::fixed(theme.name())))
                    },
                })
                .collect(),
            state,
        }
    }
}

impl ThemeGroup {
    pub fn load() -> Task<ThemeGroupMessage> {
        Task::perform(theme_store::load(), ThemeGroupMessage::StoredLoaded)
    }

    fn indicator_input(&self, from_parent: ThemeGroupFromParent) -> ShellThemeFromParent {
        ShellThemeFromParent {
            selected: self.selected,
            scheme: from_parent.scheme,
            overrides: from_parent.overrides,
        }
    }

    #[must_use]
    pub fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::Theme.title())
    }

    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
        from_parent: ThemeGroupFromParent,
    ) -> Vec<MenuItem<'node, ThemeGroupMessage>> {
        self.themes
            .iter()
            .map(|row| {
                let theme = row.theme;
                row.state.menu_item(
                    row.view(
                        config,
                        clock,
                        DrawPlacement::MenuRow(layout),
                        self.indicator_input(from_parent),
                        &self.state,
                    )
                    .map(move |message| ThemeGroupMessage::Theme(theme, message)),
                    &self.state,
                )
            })
            .collect()
    }

    #[must_use]
    pub fn card(
        &self,
        row: &NodeName,
        config: &Config,
        from_parent: ThemeGroupFromParent,
        clock: Clock,
    ) -> Option<HoverCard> {
        self.themes
            .iter()
            .find(|indicator| indicator.name() == *row)
            .map(|indicator| {
                indicator.hover_card(
                    config,
                    clock,
                    self.indicator_input(from_parent),
                    &self.state,
                )
            })
    }

    fn forward_to_rows(
        &mut self,
        message: &NodeStateMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ThemeGroupMessage> {
        NodeAction::Batch(
            self.themes
                .iter_mut()
                .map(|row| {
                    let theme = row.theme;
                    row.update(
                        ShellThemeMessage::State(message.clone()),
                        config,
                        clock,
                        &self.state,
                    )
                    .map(move |message| ThemeGroupMessage::Theme(theme, message))
                })
                .collect(),
        )
    }
}

impl ThemeGroup {
    fn pinned_rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        from_parent: ThemeGroupFromParent,
    ) -> Vec<Element<'node, ThemeGroupMessage>> {
        self.themes
            .iter()
            .flat_map(|row| {
                let theme = row.theme;
                pinned_view(row.state.effective_pin(&self.state), || {
                    row.view(
                        config,
                        clock,
                        DrawPlacement::PanelItem,
                        self.indicator_input(from_parent),
                        &self.state,
                    )
                    .map(move |message| ThemeGroupMessage::Theme(theme, message))
                })
            })
            .collect()
    }
}

impl PanelNode for ThemeGroup {
    type Message = ThemeGroupMessage;
    type FromParent<'parent> = ThemeGroupFromParent;
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, ThemeGroupMessage> {
        match placement {
            DrawPlacement::MenuHeader(layout) | DrawPlacement::MenuRow(layout) => {
                settings_group_header(
                    config,
                    layout,
                    &self.name(),
                    Phosphor::Palette(Weight::Regular).into(),
                    self.state.toggles(config, []),
                )
            }
            DrawPlacement::PanelItem => settings_panel_strip(
                config,
                Phosphor::Palette(Weight::Regular).into(),
                &self.state,
                self.pinned_rows_view(config, clock, from_parent),
            ),
            DrawPlacement::Handle(_) => IconGlyph::from(Phosphor::Palette(Weight::Regular))
                .view(config.theme.font.icon_size_px, text_color),
        }
    }

    fn update(
        &mut self,
        message: ThemeGroupMessage,
        config: &Config,
        clock: Clock,
        _parent_state: Self::ParentState<'_>,
    ) -> NodeAction<ThemeGroupMessage> {
        match message {
            ThemeGroupMessage::Theme(theme, ShellThemeMessage::Pressed) => {
                NodeAction::Shell(ShellRequest::ChooseShellTheme(theme))
            }
            ThemeGroupMessage::StoredLoaded(stored_theme) => {
                NodeAction::Shell(ShellRequest::AdoptStoredTheme(stored_theme))
            }
            ThemeGroupMessage::Selected(theme) => {
                self.selected = theme;
                NodeAction::None
            }
            ThemeGroupMessage::Theme(theme, message) => {
                let Some(row) = self.themes.iter_mut().find(|row| row.theme == theme) else {
                    return NodeAction::None;
                };
                row.update(message, config, clock, &self.state)
                    .map(move |message| ThemeGroupMessage::Theme(theme, message))
            }
            ThemeGroupMessage::State(
                message
                @ (NodeStateMessage::Restore(_) | NodeStateMessage::BusConnectionChanged(_)),
            ) => {
                let restored = self.state.update(message.clone());
                NodeAction::Batch(vec![
                    restored,
                    self.forward_to_rows(&message, config, clock),
                ])
            }
            ThemeGroupMessage::State(message) => {
                let changed = self.state.update(message);
                NodeAction::Batch(vec![
                    changed,
                    self.forward_to_rows(&NodeStateMessage::GroupChanged, config, clock),
                ])
            }
        }
    }
}
