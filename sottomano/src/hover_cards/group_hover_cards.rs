use sottomano_panel_nodes::group_indicators::node_tree::hovered_card_key;
use sottomano_surfaces::{
    hover_cards::{
        CardHeader, HoverTarget, PressAction,
        hover_card_body::hover_card_source_delivery::HoverCard,
    },
    menu_handles::node_key::NodeKey,
    window_list::{OutputWindows, WindowTarget},
    workspace_switcher::{workspace_hover_card, workspace_order_press_actions},
};

use crate::desktop_shell::DesktopShell;

impl DesktopShell {
    fn indicator_hover_card(&self, target: &HoverTarget) -> Option<HoverCard> {
        if let Some(NodeKey::Menu(topic)) = target.node_key() {
            return Some(self.topic_menu(topic).handle_card());
        }
        let card_key = hovered_card_key(target)?;
        let row_card = if let Some(row_card) = self.row_card(&card_key) {
            row_card
        } else {
            let Some(NodeKey::Group(_)) = target.node_key() else {
                return None;
            };
            HoverCard::new(Vec::new(), Vec::new(), Vec::new(), CardHeader::Unheaded)
        };
        Some(row_card.shown_for(
            target,
            &card_key,
            self.panel_alerts.summaries.row_lines(&card_key),
        ))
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
                .top_end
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
            HoverTarget::Window(WindowTarget::Inspect(window)) => Some(HoverCard::new(
                output_windows
                    .window_list
                    .process_sections(&self.window_processes),
                self.window_press_actions(*window),
                Vec::new(),
                CardHeader::Unheaded,
            )),
            HoverTarget::Window(WindowTarget::Usage(window)) => Some(HoverCard::new(
                OutputWindows::window_identity_hover_card(&self.compositor, *window, self.clock)
                    .into_iter()
                    .chain(
                        self.panel_contents
                            .panel_menus
                            .top_center
                            .agenda
                            .session_focus_group
                            .window_usage_hover_card(*window, &self.config, self.clock),
                    ),
                self.window_press_actions(*window),
                Vec::new(),
                CardHeader::Unheaded,
            )),
            HoverTarget::Workspace(workspace) => Some(HoverCard::new(
                workspace_hover_card::hover_card(
                    &self.window_snapshot,
                    &self.icon_catalog,
                    self.panel_contents
                        .panel_menus
                        .bottom_start
                        .settings
                        .compositor_styling_group
                        .app_window_layout(),
                    *workspace,
                ),
                Vec::new(),
                Vec::new(),
                CardHeader::Unheaded,
            )),
            HoverTarget::WorkspaceOrder => Some(HoverCard::new(
                Vec::new(),
                workspace_order_press_actions(),
                Vec::new(),
                CardHeader::Unheaded,
            )),
            HoverTarget::WorkspaceFolding => Some(HoverCard::new(
                Vec::new(),
                self.workspace_switcher
                    .empty_workspace_folding
                    .press_actions(),
                Vec::new(),
                CardHeader::Unheaded,
            )),
            HoverTarget::PinnedOnPanel(_) | HoverTarget::Node(_) => None,
        }
    }
}
