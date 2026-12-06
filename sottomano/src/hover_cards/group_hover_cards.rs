use sottomano_menus::group_indicators::group_indicator::IndicatorRefresh;
use sottomano_surfaces::{
    hover_cards::{
        CardHeader, HoverTarget, PressAction,
        hover_card_body::hover_card_source_delivery::HoverCard,
    },
    menu_handles::node_key::NodeKey,
    window_list::{OutputWindows, WindowTarget},
    workspace_switcher::{workspace_hover_card, workspace_order_press_actions},
};

use crate::{
    desktop_panels::{PanelZoneEntry, all_panel_entries},
    desktop_shell::DesktopShell,
};

impl DesktopShell {
    fn indicator_hover_card(&self, target: &HoverTarget) -> Option<HoverCard> {
        all_panel_entries().find_map(|entry| match entry {
            PanelZoneEntry::Menu(topic) => {
                self.topic_group_menu(topic).hover_card(target, self.clock)
            }
            PanelZoneEntry::InlineWorkspaces | PanelZoneEntry::OutputWindows => None,
        })
    }

    #[must_use]
    pub(crate) fn hovered_indicator_refresh(
        &self,
        target: &HoverTarget,
    ) -> Option<IndicatorRefresh> {
        all_panel_entries().find_map(|entry| match entry {
            PanelZoneEntry::Menu(topic) => self
                .topic_group_menu(topic)
                .with_hovered_indicator(target, |indicator| indicator.refresh.clone()),
            PanelZoneEntry::InlineWorkspaces | PanelZoneEntry::OutputWindows => None,
        })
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
            HoverTarget::Node(NodeKey::Menu(topic)) => HoverCard::new(
                Vec::new(),
                self.topic_group_menu(*topic).handle_press_actions(),
                self.handle_alerts(*topic, self.clock).lines,
                CardHeader::Unheaded,
            ),
            HoverTarget::PinnedOnPanel(_) | HoverTarget::Node(_) => None,
        }
    }
}
