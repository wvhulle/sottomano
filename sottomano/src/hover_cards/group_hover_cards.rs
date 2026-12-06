use std::borrow::Cow;

use sottomano_menus::group_indicators::node_tree::NodeCard;
use sottomano_surfaces::{
    hover_cards::{
        CardHeader, HoverTarget, IndicatorKey, PressAction,
        hover_card_body::hover_card_source_delivery::HoverCard,
    },
    indicator_group_identity::NodeName,
    menu_handles::node_key::NodeKey,
    window_list::{OutputWindows, WindowTarget},
    workspace_switcher::{workspace_hover_card, workspace_order_press_actions},
};

use crate::desktop_shell::DesktopShell;

impl DesktopShell {
    fn indicator_hover_card(&self, target: &HoverTarget) -> Option<HoverCard> {
        let key = target.node_key()?;
        let row_key = match key {
            NodeKey::Menu(topic) => return self.topic_menu(topic).handle_card(),
            NodeKey::Row(indicator) => indicator,
            NodeKey::Group(identity) => IndicatorKey {
                name: Cow::Borrowed(identity.family.title()),
                group: identity,
            },
            NodeKey::Section { .. } | NodeKey::DbusMenuItem(_) | NodeKey::LauncherSubmenu(_) => {
                return None;
            }
        };
        let header = match target {
            HoverTarget::PinnedOnPanel(panel_pin) => CardHeader::Pinned {
                group_title: NodeName::fixed(row_key.group.family.title()),
                pin: panel_pin.clone(),
            },
            HoverTarget::Node(_)
            | HoverTarget::Window(_)
            | HoverTarget::Workspace(_)
            | HoverTarget::WorkspaceOrder
            | HoverTarget::WorkspaceFolding => CardHeader::Unheaded,
        };
        let NodeCard {
            sections,
            press_actions,
        } = self.row_card(&row_key);
        HoverCard::new(
            sections,
            press_actions,
            self.panel_alerts.row_lines(&row_key),
            header,
        )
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
                            .top_center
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
                        .bottom_start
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
