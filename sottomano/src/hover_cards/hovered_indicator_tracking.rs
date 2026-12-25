use iced::Task;
use sottomano_compositor_model::compositor_backend::CompositorBackend;
use sottomano_panel_menus::panel_menus::menu_routing::PanelMenusMessage;
use sottomano_panel_nodes::{
    group_indicators::node_tree::NodeStateMessage,
    group_menus::group_menu_state::{GroupMenuPin, HoveredNode},
};
use sottomano_surfaces::{
    hover_cards::HoverTarget, menu_handles::node_key::NodeKey, window_list::WindowInspection,
};

use crate::{desktop_shell::DesktopShell, shell_message::Message};

impl<Backend: CompositorBackend> DesktopShell<Backend> {
    pub fn refresh_hovered_indicator(&mut self) -> Task<Message> {
        self.update_panel_menus(PanelMenusMessage::Shared(NodeStateMessage::Focus(
            self.menu_focus(),
        )))
    }

    pub fn retarget_hover_indicators(&mut self) -> Task<Message> {
        let hovered_target = self.hovered_indicator_target();
        let hovered_node = match &hovered_target {
            Some(HoverTarget::Node(node @ (NodeKey::Row(_) | NodeKey::Group(_)))) => {
                HoveredNode::Node(node.clone())
            }
            Some(HoverTarget::PinnedOnPanel(panel_pin)) => match &panel_pin.entry {
                GroupMenuPin::Item(indicator) => HoveredNode::Node(NodeKey::Row(indicator.clone())),
                GroupMenuPin::Group(group) => HoveredNode::Node(NodeKey::Group(group.clone())),
            },
            Some(_) | None => HoveredNode::Nothing,
        };
        self.panel_contents.group_menus.track_hovered(hovered_node);

        self.panel_contents
            .output_windows
            .follow_window_inspection(
                &self.compositor,
                hovered_target
                    .as_ref()
                    .map_or(WindowInspection::Idle, WindowInspection::from),
                &self.config,
                self.clock,
            )
            .map(Message::OutputWindows)
    }
}
