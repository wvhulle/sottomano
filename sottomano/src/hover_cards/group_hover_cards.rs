use sottomano_compositor_model::{compositor_backend::CompositorBackend, compositor_ids::WindowId};
use sottomano_panel_nodes::group_indicators::node_tree::{CardOffer, hovered_card_key};
use sottomano_surfaces::{
    hover_cards::{
        HoverTarget, PressAction,
        hover_card_body::shown_hover_card::{HoverCard, ShownHoverCard},
    },
    menu_handles::node_key::NodeKey,
    window_list::workspace_window_rows::browser_page_sections,
    workspace_switcher::{workspace_hover_card, workspace_order_press_actions},
};

use crate::desktop_shell::DesktopShell;

impl<Backend: CompositorBackend> DesktopShell<Backend> {
    fn indicator_hover_card(&self, target: &HoverTarget) -> Option<ShownHoverCard> {
        if let Some(NodeKey::Menu(topic)) = target.node_key() {
            return Some(ShownHoverCard::Floating(
                self.topic_menu(topic).handle_card(),
            ));
        }
        let card_key = hovered_card_key(target)?;
        let row_card = if let CardOffer::Card(row_card) = self.row_card(&card_key) {
            row_card
        } else {
            let Some(NodeKey::Group(_)) = target.node_key() else {
                return None;
            };
            HoverCard::new(Vec::new(), Vec::new(), Vec::new())
        };
        Some(row_card.shown_for(
            target,
            &card_key,
            self.panel_alerts.row_lines.row_lines(&card_key),
        ))
    }

    #[must_use]
    pub fn described_hover_card(&self, target: &HoverTarget) -> Option<ShownHoverCard> {
        self.indicator_hover_card(target).or_else(|| {
            self.standalone_hover_card(target)
                .map(ShownHoverCard::Floating)
        })
    }

    fn window_press_actions(&self, window: WindowId) -> Vec<PressAction> {
        self.panel_contents.output_windows.window_press_actions(
            &self.window_snapshot,
            self.panel_contents
                .panel_menus
                .top_end
                .media
                .window_sounds(),
            window,
            &self.config,
        )
    }

    fn standalone_hover_card(&self, target: &HoverTarget) -> Option<HoverCard> {
        let output_windows = &self.panel_contents.output_windows;
        match target {
            HoverTarget::Window(window) => Some(HoverCard::new(
                self.window_snapshot
                    .all_windows()
                    .filter(|window_entry| window_entry.id == *window)
                    .flat_map(browser_page_sections)
                    .chain(
                        output_windows
                            .window_list
                            .process_sections(&self.window_processes),
                    )
                    .collect::<Vec<_>>(),
                self.window_press_actions(*window),
                Vec::new(),
            )),
            HoverTarget::Workspace(workspace) => Some(HoverCard::new(
                workspace_hover_card::hover_card(
                    &self.window_snapshot,
                    &self.icon_catalog,
                    self.panel_contents
                        .panel_menus
                        .bottom_start
                        .settings
                        .shell_settings
                        .windows
                        .app_window_layout(),
                    *workspace,
                    &self.workspace_switcher.captured_window_images,
                    &self.config,
                    self.clock,
                ),
                Vec::new(),
                Vec::new(),
            )),
            HoverTarget::WorkspaceOrder => Some(HoverCard::new(
                Vec::new(),
                workspace_order_press_actions(),
                Vec::new(),
            )),
            HoverTarget::WorkspaceFolding => Some(HoverCard::new(
                Vec::new(),
                self.workspace_switcher
                    .empty_workspace_folding
                    .press_actions(),
                Vec::new(),
            )),
            HoverTarget::PinnedOnPanel(_) | HoverTarget::Node(_) => None,
        }
    }
}
