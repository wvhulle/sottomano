use std::{
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{
    popovers::{MenuItem, MenuRowLayout},
    theming::text_color,
};
use iced::Element;
use sottomano_panel_nodes::{
    group_indicators::{
        node_tree::{
            CardOffer, ChildEvent, ChildNodes, DrawPlacement, GroupHeadline, GroupState,
            HeadlineValue, IndicatorNode, KeyedChildEvent, NodeAction, NodeGestures, NodeOpening,
            NodeStateMessage, Presence, panel_node::PanelNode,
        },
        toggle_control::{SwitchPosition, SwitchPresses},
    },
    layer_appearance_controls::{
        AppearanceMessage, LayerAppearanceControls, layer_indicators::layer_indicators,
    },
    menu_update::ShellRequest,
    setting_indicators::{
        SettingMessage,
        setting_switch::{SettingSwitch, SwitchReading},
    },
};
use sottomano_shell_themes::layer_appearance::ShellLayer;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupKey, NodeName},
    indicator_keys::sidebar_setting_indicators::SidebarIndicatorKey,
    workspace_switcher::switcher_state::{
        WorkspaceSwitcher, WorkspaceSwitcherMessage, WorkspacesPlacement,
    },
};
use sottomano_toml_config::Config;

#[derive(Debug, Clone)]
pub enum SidebarSettingsMessage {
    Appearance(AppearanceMessage),
    Indicator(KeyedChildEvent<SidebarIndicatorKey, SettingMessage>),
    State(NodeStateMessage),
}

#[derive(Clone, Copy)]
pub struct SidebarSettingsInput<'parent> {
    pub layer: &'parent LayerAppearanceControls,
    pub workspace_switcher: &'parent WorkspaceSwitcher,
}

impl<'parent> From<SidebarSettingsInput<'parent>> for &'parent LayerAppearanceControls {
    fn from(input: SidebarSettingsInput<'parent>) -> Self {
        input.layer
    }
}

pub struct SidebarSettingsGroup {
    pub layer: LayerAppearanceControls,
    pub indicators: ChildNodes<SidebarSettingsGroup>,
    pub state: GroupState,
}

impl Default for SidebarSettingsGroup {
    fn default() -> Self {
        let state = GroupState::from(IndicatorGroupKey::sole(
            IndicatorGroupFamily::SidebarSettings,
        ));
        let indicators = layer_indicators::<SidebarSettingsGroup>(&state, |input| {
            match input.workspace_switcher.placement {
                WorkspacesPlacement::Sidebar => Presence::Listed,
                WorkspacesPlacement::BottomPanel => Presence::Unlisted,
            }
        })
        .quiet(
            &state,
            SidebarIndicatorKey::WorkspacesSidebar,
            SettingSwitch::<SidebarSettingsGroup>::new(
                SidebarIndicatorKey::WorkspacesSidebar.title(),
                |_position| Phosphor::SidebarSimple(Weight::Regular),
                SwitchPresses {
                    turning_on: "move workspaces to a sidebar on the left edge",
                    turning_off: "move workspaces inline into the bottom panel",
                },
                |input| {
                    SwitchReading::from(SwitchPosition::from(input.workspace_switcher.placement))
                },
            ),
        )
        .quiet(
            &state,
            SidebarIndicatorKey::AutoCollapse,
            SettingSwitch::<SidebarSettingsGroup>::new(
                SidebarIndicatorKey::AutoCollapse.title(),
                |_position| Phosphor::CaretUp(Weight::Regular),
                SwitchPresses {
                    turning_on: "fold empty workspaces away while they are unused",
                    turning_off: "keep empty workspaces listed",
                },
                |input| {
                    SwitchReading::from(SwitchPosition::from(
                        input.workspace_switcher.empty_workspace_folding.mode,
                    ))
                },
            ),
        );
        Self {
            layer: LayerAppearanceControls::from(ShellLayer::Sidebar),
            indicators,
            state,
        }
    }
}

impl From<KeyedChildEvent<SidebarIndicatorKey, SettingMessage>> for SidebarSettingsMessage {
    fn from(event: KeyedChildEvent<SidebarIndicatorKey, SettingMessage>) -> Self {
        SidebarSettingsMessage::Indicator(event)
    }
}

impl From<NodeStateMessage> for SidebarSettingsMessage {
    fn from(message: NodeStateMessage) -> Self {
        SidebarSettingsMessage::State(message)
    }
}

impl Index<SidebarIndicatorKey> for SidebarSettingsGroup {
    type Output = dyn IndicatorNode<SidebarSettingsGroup>;

    fn index(&self, key: SidebarIndicatorKey) -> &Self::Output {
        &self.indicators[key]
    }
}

impl PanelNode for SidebarSettingsGroup {
    type ChildKey = SidebarIndicatorKey;
    type Child = dyn IndicatorNode<SidebarSettingsGroup>;
    type ChildMessage = SettingMessage;
    type ChildInput<'parent> = SidebarSettingsInput<'parent>;
    type Message = SidebarSettingsMessage;

    fn child_keys(&self) -> impl Iterator<Item = SidebarIndicatorKey> {
        self.indicators.entries.keys().copied()
    }
}

impl Display for SidebarSettingsGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::SidebarSettings.title())
    }
}

impl SidebarSettingsGroup {
    const fn input<'node>(
        &'node self,
        workspace_switcher: &'node WorkspaceSwitcher,
    ) -> SidebarSettingsInput<'node> {
        SidebarSettingsInput {
            layer: &self.layer,
            workspace_switcher,
        }
    }

    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
        workspace_switcher: &'node WorkspaceSwitcher,
    ) -> Vec<MenuItem<'node, SidebarSettingsMessage>> {
        self.indicators.menu_rows(
            self.input(workspace_switcher),
            &self.state,
            config,
            clock,
            layout,
        )
    }

    #[must_use]
    pub fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        workspace_switcher: &'node WorkspaceSwitcher,
    ) -> Element<'node, SidebarSettingsMessage> {
        self.indicators.group_view(
            GroupHeadline {
                title: self.to_string(),
                icon: IconGlyph::from(Phosphor::Sidebar(Weight::Regular))
                    .view(config.theme.font.icon_size_px, text_color),
                value: HeadlineValue::Absent,
                gestures: NodeGestures::default(),
            },
            self.input(workspace_switcher),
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
        workspace_switcher: &WorkspaceSwitcher,
    ) -> CardOffer {
        self.indicators
            .named_card(row, self.input(workspace_switcher), config, clock)
    }

    fn change_setting(
        &mut self,
        key: SidebarIndicatorKey,
        message: SettingMessage,
    ) -> NodeAction<SidebarSettingsMessage> {
        let toggled = match key {
            SidebarIndicatorKey::Layer(layer_key) => {
                return self
                    .layer
                    .update(layer_key, message)
                    .map(SidebarSettingsMessage::Indicator);
            }
            SidebarIndicatorKey::WorkspacesSidebar => WorkspaceSwitcherMessage::TogglePlacement,
            SidebarIndicatorKey::AutoCollapse => WorkspaceSwitcherMessage::ToggleEmptyWorkspaces,
        };
        match message {
            SettingMessage::Pressed => NodeAction::Shell(ShellRequest::WorkspaceSwitcher(toggled)),
            SettingMessage::ResetToTheme | SettingMessage::Controlled(_) => NodeAction::None,
        }
    }

    pub fn update(
        &mut self,
        message: SidebarSettingsMessage,
    ) -> NodeAction<SidebarSettingsMessage> {
        match message {
            SidebarSettingsMessage::Appearance(message) => {
                self.layer.adopt(message);
                NodeAction::None
            }
            SidebarSettingsMessage::Indicator(KeyedChildEvent { key, event }) => match event {
                ChildEvent::Node(message) => self.change_setting(key, message),
                ChildEvent::State(message) => {
                    self.indicators
                        .child_state_changed(key, message, &self.state)
                }
            },
            SidebarSettingsMessage::State(message) => {
                let changed = self.indicators.state_changed(message, &mut self.state);
                if self.state.opening() == NodeOpening::Closed {
                    self.layer.close();
                }
                changed
            }
        }
    }
}
