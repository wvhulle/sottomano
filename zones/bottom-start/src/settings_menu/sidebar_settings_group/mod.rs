use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::theming::text_color;
use iced::Subscription;
use sottomano_panel_nodes::{
    group_indicators::{
        node_tree::{
            ChildEvent, DrawPlacement, GroupHeadline, GroupNode, GroupState, HeadlineValue,
            IndicatorNode, KeyedChildEvent, KeyedGroupMessage, Liveness, NodeAction, NodeGestures,
            NodeStateMessage, Presence, group_state_changed, indicator_state_changed,
            panel_node::PanelNode,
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
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    indicator_group_key::IndicatorGroupFamily,
    indicator_keys::sidebar_setting_indicators::SidebarIndicatorKey,
    menu_handles::menu_group_keys::SettingsGroupKey,
    workspace_switcher::switcher_state::{
        WorkspaceSwitcher, WorkspaceSwitcherMessage, WorkspacesPlacement,
    },
};
use sottomano_toml_config::Config;

use crate::settings_menu::{SettingsInput, SettingsMenu, menu_routing::SettingsMenuMessage};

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
    pub indicators: BTreeMap<SidebarIndicatorKey, Box<dyn IndicatorNode<SidebarSettingsGroup>>>,
    pub state: GroupState,
}

impl Default for SidebarSettingsGroup {
    fn default() -> Self {
        let state = GroupState::default();
        let mut indicators = layer_indicators::<SidebarSettingsGroup>(|input| {
            match input.workspace_switcher.placement {
                WorkspacesPlacement::Sidebar => Presence::Listed,
                WorkspacesPlacement::BottomPanel => Presence::Unlisted,
            }
        });
        let group_indicators: [(
            SidebarIndicatorKey,
            Box<dyn IndicatorNode<SidebarSettingsGroup>>,
        ); 2] = [
            (
                SidebarIndicatorKey::WorkspacesSidebar,
                Box::new(SettingSwitch::<SidebarSettingsGroup>::new(
                    SidebarIndicatorKey::WorkspacesSidebar.title(),
                    |_position| Phosphor::SidebarSimple(Weight::Regular),
                    SwitchPresses {
                        turning_on: "move workspaces to a sidebar on the left edge",
                        turning_off: "move workspaces inline into the bottom panel",
                    },
                    |input| {
                        SwitchReading::from(SwitchPosition::from(
                            input.workspace_switcher.placement,
                        ))
                    },
                )),
            ),
            (
                SidebarIndicatorKey::AutoCollapse,
                Box::new(SettingSwitch::<SidebarSettingsGroup>::new(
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
                )),
            ),
        ];
        indicators.extend(group_indicators);
        Self { indicators, state }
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
        self.indicators[&key].as_ref()
    }
}

impl PanelNode for SidebarSettingsGroup {
    type ChildKey = SidebarIndicatorKey;
    type Child = dyn IndicatorNode<SidebarSettingsGroup>;
    type ChildMessage = SettingMessage;
    type ChildInput<'parent> = SidebarSettingsInput<'parent>;
    type Message = SidebarSettingsMessage;

    fn child_keys(&self) -> impl Iterator<Item = SidebarIndicatorKey> {
        self.indicators.keys().copied()
    }
}

impl Display for SidebarSettingsGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::SidebarSettings.title())
    }
}

impl GroupNode for SidebarSettingsGroup {
    type Parent = SettingsMenu;

    fn group_state(&self) -> &GroupState {
        &self.state
    }

    fn child_input<'node>(&'node self, input: SettingsInput<'node>) -> SidebarSettingsInput<'node> {
        SidebarSettingsInput {
            layer: &input.parent_state.shell_settings.sidebar,
            workspace_switcher: input.parent_state.workspace_switcher,
        }
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::Sidebar(Weight::Regular).into()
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
            icon: self
                .node_glyph()
                .view(config.theme.font.icon_size_px, text_color),
            value: HeadlineValue::Absent,
            gestures: NodeGestures::default(),
        }
    }

    fn subscription(
        &self,
        _input: SettingsInput<'_>,
        _config: &Config,
    ) -> Subscription<SidebarSettingsMessage> {
        Subscription::none()
    }

    fn update(
        &mut self,
        group_key: &SettingsGroupKey,
        message: SidebarSettingsMessage,
        _input: SettingsInput<'_>,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<SidebarSettingsMessage> {
        match message {
            SidebarSettingsMessage::Indicator(KeyedChildEvent {
                key,
                event: ChildEvent::State(message),
            }) => {
                indicator_state_changed(&mut self.indicators, key, message, group_key, &self.state)
            }
            SidebarSettingsMessage::State(message) => {
                group_state_changed(&mut self.indicators, message, group_key, &mut self.state)
            }
            SidebarSettingsMessage::Indicator(KeyedChildEvent {
                key: SidebarIndicatorKey::WorkspacesSidebar,
                event: ChildEvent::Node(SettingMessage::Pressed),
            }) => NodeAction::Shell(ShellRequest::WorkspaceSwitcher(
                WorkspaceSwitcherMessage::TogglePlacement,
            )),
            SidebarSettingsMessage::Indicator(KeyedChildEvent {
                key: SidebarIndicatorKey::AutoCollapse,
                event: ChildEvent::Node(SettingMessage::Pressed),
            }) => NodeAction::Shell(ShellRequest::WorkspaceSwitcher(
                WorkspaceSwitcherMessage::ToggleEmptyWorkspaces,
            )),
            _ => NodeAction::None,
        }
    }

    fn parent_reading_liveness(&self) -> Liveness {
        self.state.liveness()
    }
}

impl From<KeyedGroupMessage<SettingsGroupKey, SidebarSettingsMessage>> for SettingsMenuMessage {
    fn from(keyed: KeyedGroupMessage<SettingsGroupKey, SidebarSettingsMessage>) -> Self {
        SettingsMenuMessage::SidebarSettings(keyed.message)
    }
}

impl TryFrom<SettingsMenuMessage> for SidebarSettingsMessage {
    type Error = SettingsMenuMessage;

    fn try_from(message: SettingsMenuMessage) -> Result<Self, SettingsMenuMessage> {
        match message {
            SettingsMenuMessage::SidebarSettings(message) => Ok(message),
            other => Err(other),
        }
    }
}
