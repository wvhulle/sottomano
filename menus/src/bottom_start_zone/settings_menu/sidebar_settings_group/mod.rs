use corredo::{
    popovers::{MenuItem, MenuRowEmphasis, MenuRowLayout},
    theming::text_color,
};
use iced::{Element, Task};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::hover_card_body::hover_card_source_delivery::HoverCard,
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    shell_theme::shell_layer_appearance::ShellLayer,
    workspace_switcher::{
        empty_workspace_folding::EmptyWorkspaces,
        switcher_state::{WorkspaceSwitcher, WorkspaceSwitcherMessage, WorkspacesPlacement},
    },
};
use sottomano_toml_config::Config;

use crate::{
    bottom_start_zone::settings_menu::{
        layer_appearance_controls::{AppearanceMessage, LayerAppearanceControls},
        setting_switch_row::{SettingSwitchRow, SwitchRowFromParent, SwitchRowMessage},
        settings_group_header::{pinned_view, settings_group_header, settings_panel_strip},
    },
    group_indicators::{
        node_tree::{
            CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeOpening,
            NodeStateMessage, PanelNode,
        },
        toggle_control::{SwitchPosition, SwitchPresses},
    },
    panel_menus::menu_update::ShellRequest,
};

const WORKSPACES_SIDEBAR_NAME: &str = "Workspaces sidebar";
const AUTO_COLLAPSE_NAME: &str = "Auto-collapse unused workspaces";

impl From<WorkspacesPlacement> for SwitchPosition {
    fn from(placement: WorkspacesPlacement) -> Self {
        match placement {
            WorkspacesPlacement::Sidebar => SwitchPosition::On,
            WorkspacesPlacement::BottomPanel => SwitchPosition::Off,
        }
    }
}

impl From<EmptyWorkspaces> for SwitchPosition {
    fn from(empty_workspaces_mode: EmptyWorkspaces) -> Self {
        match empty_workspaces_mode {
            EmptyWorkspaces::Folded => SwitchPosition::On,
            EmptyWorkspaces::Shown => SwitchPosition::Off,
        }
    }
}

#[derive(Debug, Clone)]
pub enum SidebarSettingsMessage {
    WorkspacesSidebar(SwitchRowMessage),
    AutoCollapse(SwitchRowMessage),
    Appearance(AppearanceMessage),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for SidebarSettingsMessage {
    fn from(message: NodeStateMessage) -> Self {
        SidebarSettingsMessage::State(message)
    }
}

pub struct SidebarSettingsGroup {
    pub layer: LayerAppearanceControls,
    pub workspaces_sidebar: SettingSwitchRow<WorkspacesPlacement>,
    pub auto_collapse: SettingSwitchRow<EmptyWorkspaces>,
    pub state: GroupState,
}

impl Default for SidebarSettingsGroup {
    fn default() -> Self {
        let state = GroupState::from(IndicatorGroupIdentity::sole(
            IndicatorGroupFamily::SidebarSettings,
        ));
        let row_state = |name| IndicatorState::from(state.row_key(NodeName::fixed(name)));
        Self {
            layer: LayerAppearanceControls::new(ShellLayer::Sidebar, &state),
            workspaces_sidebar: SettingSwitchRow {
                name: WORKSPACES_SIDEBAR_NAME,
                glyph: |_| Phosphor::SidebarSimple(Weight::Regular),
                presses: SwitchPresses {
                    turning_on: "move workspaces to a sidebar on the left edge",
                    turning_off: "move workspaces inline into the bottom panel",
                },
                state: row_state(WORKSPACES_SIDEBAR_NAME),
            },
            auto_collapse: SettingSwitchRow {
                name: AUTO_COLLAPSE_NAME,
                glyph: |_| Phosphor::CaretUp(Weight::Regular),
                presses: SwitchPresses {
                    turning_on: "fold empty workspaces away while they are unused",
                    turning_off: "keep empty workspaces listed",
                },
                state: row_state(AUTO_COLLAPSE_NAME),
            },
            state,
        }
    }
}

impl SidebarSettingsGroup {
    pub fn load() -> Task<SidebarSettingsMessage> {
        LayerAppearanceControls::load(ShellLayer::Sidebar).map(SidebarSettingsMessage::Appearance)
    }

    #[must_use]
    pub fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::SidebarSettings.title())
    }

    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
        workspace_switcher: &WorkspaceSwitcher,
    ) -> Vec<MenuItem<'node, SidebarSettingsMessage>> {
        let place = DrawPlacement::MenuRow(layout);
        let layer_rows = match workspace_switcher.placement {
            WorkspacesPlacement::Sidebar => {
                self.layer.rows_view(config, clock, layout, &self.state)
            }
            WorkspacesPlacement::BottomPanel => Vec::new(),
        };
        [self.workspaces_sidebar.state.menu_item(
            self.workspaces_sidebar
                .view(
                    config,
                    clock,
                    place,
                    SwitchRowFromParent {
                        setting: workspace_switcher.placement,
                    },
                    &self.state,
                )
                .map(SidebarSettingsMessage::WorkspacesSidebar),
            &self.state,
        )]
        .into_iter()
        .chain(
            layer_rows
                .into_iter()
                .map(|row| row.map(SidebarSettingsMessage::Appearance)),
        )
        .chain([self.auto_collapse.state.menu_item(
            self.auto_collapse
                .view(
                    config,
                    clock,
                    place,
                    SwitchRowFromParent {
                        setting: workspace_switcher.empty_workspace_folding.mode,
                    },
                    &self.state,
                )
                .map(SidebarSettingsMessage::AutoCollapse),
            &self.state,
        )])
        .collect()
    }

    #[must_use]
    pub fn card(
        &self,
        row: &NodeName,
        config: &Config,
        workspace_switcher: &WorkspaceSwitcher,
        clock: Clock,
    ) -> Option<HoverCard> {
        match self.layer.card(row, config, clock, &self.state) {
            Some(card) => Some(card),
            None if *row == self.workspaces_sidebar.name() => {
                Some(self.workspaces_sidebar.hover_card(
                    config,
                    clock,
                    SwitchRowFromParent {
                        setting: workspace_switcher.placement,
                    },
                    &self.state,
                ))
            }
            None if *row == self.auto_collapse.name() => Some(self.auto_collapse.hover_card(
                config,
                clock,
                SwitchRowFromParent {
                    setting: workspace_switcher.empty_workspace_folding.mode,
                },
                &self.state,
            )),
            None => None,
        }
    }

    fn forward_to_rows(
        &mut self,
        message: &NodeStateMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<SidebarSettingsMessage> {
        NodeAction::Batch(vec![
            self.layer
                .forward_to_rows(message, config, clock, &self.state)
                .map(SidebarSettingsMessage::Appearance),
            self.workspaces_sidebar
                .update(
                    SwitchRowMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(SidebarSettingsMessage::WorkspacesSidebar),
            self.auto_collapse
                .update(
                    SwitchRowMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(SidebarSettingsMessage::AutoCollapse),
        ])
    }
}

impl SidebarSettingsGroup {
    fn pinned_rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        workspace_switcher: &'node WorkspaceSwitcher,
    ) -> Vec<Element<'node, SidebarSettingsMessage>> {
        let place = DrawPlacement::PanelItem;
        pinned_view(
            self.workspaces_sidebar.state.effective_pin(&self.state),
            || {
                self.workspaces_sidebar
                    .view(
                        config,
                        clock,
                        place,
                        SwitchRowFromParent {
                            setting: workspace_switcher.placement,
                        },
                        &self.state,
                    )
                    .map(SidebarSettingsMessage::WorkspacesSidebar)
            },
        )
        .into_iter()
        .chain(
            match workspace_switcher.placement {
                WorkspacesPlacement::Sidebar => self.layer.pinned_views(config, clock, &self.state),
                WorkspacesPlacement::BottomPanel => Vec::new(),
            }
            .into_iter()
            .map(|row| row.map(SidebarSettingsMessage::Appearance)),
        )
        .chain(pinned_view(
            self.auto_collapse.state.effective_pin(&self.state),
            || {
                self.auto_collapse
                    .view(
                        config,
                        clock,
                        place,
                        SwitchRowFromParent {
                            setting: workspace_switcher.empty_workspace_folding.mode,
                        },
                        &self.state,
                    )
                    .map(SidebarSettingsMessage::AutoCollapse)
            },
        ))
        .collect()
    }
}

impl PanelNode for SidebarSettingsGroup {
    type Message = SidebarSettingsMessage;
    type FromParent<'parent> = &'parent WorkspaceSwitcher;
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, SidebarSettingsMessage> {
        match placement {
            DrawPlacement::MenuHeader(layout) | DrawPlacement::MenuRow(layout) => {
                settings_group_header(
                    config,
                    layout,
                    &self.name(),
                    Phosphor::Sidebar(Weight::Regular).into(),
                    self.state.toggles(config, MenuRowEmphasis::Plain),
                )
            }
            DrawPlacement::PanelItem => settings_panel_strip(
                config,
                Phosphor::Sidebar(Weight::Regular).into(),
                &self.state,
                self.pinned_rows_view(config, clock, from_parent),
            ),
            DrawPlacement::Handle(_) => IconGlyph::from(Phosphor::Sidebar(Weight::Regular))
                .view(config.theme.font.icon_size_px, text_color),
        }
    }

    fn update(
        &mut self,
        message: SidebarSettingsMessage,
        config: &Config,
        clock: Clock,
        _parent_state: Self::ParentState<'_>,
    ) -> NodeAction<SidebarSettingsMessage> {
        match message {
            SidebarSettingsMessage::WorkspacesSidebar(SwitchRowMessage::Pressed) => {
                NodeAction::Shell(ShellRequest::WorkspaceSwitcher(
                    WorkspaceSwitcherMessage::TogglePlacement,
                ))
            }
            SidebarSettingsMessage::AutoCollapse(SwitchRowMessage::Pressed) => NodeAction::Shell(
                ShellRequest::WorkspaceSwitcher(WorkspaceSwitcherMessage::ToggleEmptyWorkspaces),
            ),
            SidebarSettingsMessage::WorkspacesSidebar(message) => self
                .workspaces_sidebar
                .update(message, config, clock, &self.state)
                .map(SidebarSettingsMessage::WorkspacesSidebar),
            SidebarSettingsMessage::AutoCollapse(message) => self
                .auto_collapse
                .update(message, config, clock, &self.state)
                .map(SidebarSettingsMessage::AutoCollapse),
            SidebarSettingsMessage::Appearance(appearance) => self
                .layer
                .update(appearance, config, clock, &self.state)
                .map(SidebarSettingsMessage::Appearance),
            SidebarSettingsMessage::State(
                message @ (NodeStateMessage::Restore(_) | NodeStateMessage::Buses(_)),
            ) => {
                let restored = self.state.update(message.clone());
                NodeAction::Batch(vec![
                    restored,
                    self.forward_to_rows(&message, config, clock),
                ])
            }
            SidebarSettingsMessage::State(message) => {
                let changed = self.state.update(message);
                if self.state.opening() == NodeOpening::Closed {
                    self.layer.close();
                }
                NodeAction::Batch(vec![
                    changed,
                    self.forward_to_rows(&NodeStateMessage::GroupChanged, config, clock),
                ])
            }
        }
    }
}
