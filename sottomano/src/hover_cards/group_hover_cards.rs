use sottomano_menus::group_indicators::panel_node::{ErasedNode, NodeKey, NodeRefresh};
use sottomano_surfaces::{
    hover_cards::{
        CardHeader, HoverTarget, PressAction,
        hover_card_body::hover_card_source_delivery::HoverCard,
    },
    indicator_group_identity::NodeName,
    window_list::{OutputWindows, WindowTarget},
    workspace_switcher::{workspace_hover_card, workspace_order_press_actions},
};

use crate::desktop_shell::DesktopShell;

impl DesktopShell {
    fn indicator_hover_card(&self, target: &HoverTarget) -> Option<HoverCard> {
        let key = target.node_key()?;
        if let NodeKey::Menu(topic) = key {
            return self.topic_group_menu(topic).handle_card(self.clock);
        }
        let header = match target {
            HoverTarget::PinnedOnPanel(panel_pin) => CardHeader::Pinned {
                group_title: self.group_title_of(&key)?,
                pin: panel_pin.clone(),
            },
            HoverTarget::Node(_)
            | HoverTarget::Window(_)
            | HoverTarget::Workspace(_)
            | HoverTarget::WorkspaceOrder
            | HoverTarget::WorkspaceFolding => CardHeader::Unheaded,
        };
        match self.panel_node_with(&key)? {
            ErasedNode::Group(group) => group.handle_card(
                header,
                &self.config,
                &self.panel_contents.group_menus,
                self.clock,
            ),
            ErasedNode::Indicator(indicator) => {
                let NodeKey::Row(indicator_key) = key else {
                    return None;
                };
                let watch = self.panel_contents.group_menus.watch_of(
                    &indicator_key,
                    indicator.as_ref(),
                    &self.config,
                );
                indicator.card(
                    indicator.press_actions(&self.config),
                    header,
                    indicator_key,
                    watch,
                    &self.config,
                    self.clock,
                )
            }
            ErasedNode::Section(_) | ErasedNode::Source(_) => None,
        }
    }

    fn group_title_of(&self, key: &NodeKey) -> Option<NodeName> {
        let group_key = match key {
            NodeKey::Row(indicator) => NodeKey::Group(indicator.group.clone()),
            other_key => other_key.clone(),
        };
        Some(self.panel_node_with(&group_key)?.name())
    }

    #[must_use]
    pub(crate) fn hovered_indicator_refresh(&self, target: &HoverTarget) -> NodeRefresh {
        let Some(node) = target
            .node_key()
            .and_then(|node_key| self.panel_node_with(&node_key))
        else {
            return NodeRefresh::Unrefreshable;
        };
        match node {
            ErasedNode::Group(group) => group.headline().refresh(&self.config),
            ErasedNode::Indicator(indicator) => indicator.refresh(&self.config),
            ErasedNode::Section(_) | ErasedNode::Source(_) => NodeRefresh::Unrefreshable,
        }
    }

    #[must_use]
    pub fn described_hover_card(&self, target: &HoverTarget) -> Option<HoverCard> {
        self.indicator_hover_card(target)
            .or_else(|| self.standalone_hover_card(target))
    }

    fn window_press_actions(&self, window: u64) -> Vec<PressAction> {
        self.panel_contents.output_windows.window_press_actions(
            &self.window_snapshot,
            self.panel_contents
                .panel_menus
                .media
                .audio_group
                .window_sounds(),
            window,
            &self.config,
        )
    }

    fn standalone_hover_card(&self, target: &HoverTarget) -> Option<HoverCard> {
        let output_windows = &self.panel_contents.output_windows;
        match target {
            HoverTarget::Window(WindowTarget::Inspect(window)) => HoverCard::new(
                output_windows
                    .window_list
                    .process_sections(&self.window_processes),
                self.window_press_actions(*window),
                Vec::new(),
                CardHeader::Unheaded,
            ),
            HoverTarget::Window(WindowTarget::Usage(window)) => HoverCard::new(
                OutputWindows::window_identity_hover_card(&self.compositor, *window, self.clock)
                    .into_iter()
                    .chain(
                        self.panel_contents
                            .panel_menus
                            .agenda
                            .session_focus_group
                            .window_usage_hover_card(*window, &self.config, self.clock),
                    ),
                self.window_press_actions(*window),
                Vec::new(),
                CardHeader::Unheaded,
            ),
            HoverTarget::Workspace(workspace) => HoverCard::new(
                workspace_hover_card::hover_card(
                    &self.window_snapshot,
                    &self.icon_catalog,
                    self.panel_contents
                        .panel_menus
                        .settings
                        .compositor_styling_group
                        .app_window_layout(),
                    *workspace,
                ),
                Vec::new(),
                Vec::new(),
                CardHeader::Unheaded,
            ),
            HoverTarget::WorkspaceOrder => HoverCard::new(
                Vec::new(),
                workspace_order_press_actions(),
                Vec::new(),
                CardHeader::Unheaded,
            ),
            HoverTarget::WorkspaceFolding => HoverCard::new(
                Vec::new(),
                self.workspace_switcher
                    .empty_workspace_folding
                    .press_actions(),
                Vec::new(),
                CardHeader::Unheaded,
            ),
            HoverTarget::PinnedOnPanel(_) | HoverTarget::Node(_) => None,
        }
    }
}
