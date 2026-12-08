pub(crate) mod bottom_panel;
pub(crate) mod panel_bar_view;
pub(crate) mod panel_slot_drag;
pub(crate) mod top_panel;
pub(crate) mod window_list;
pub(crate) mod workspace_sidebar;

use sottomano_panel_nodes::group_menus::group_menu_state::GroupMenuTopic;
use sottomano_toml_config::screen_edges::Position;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PanelZone {
    Start,
    Center,
    End,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PanelZoneEntry {
    Menu(GroupMenuTopic),
    InlineWorkspaces,
    OutputWindows,
}

pub(crate) struct PanelBarComposition {
    pub position: Position,
    pub(crate) start: &'static [PanelZoneEntry],
    pub(crate) center: &'static [PanelZoneEntry],
    pub(crate) end: &'static [PanelZoneEntry],
}

impl PanelBarComposition {
    pub(crate) const fn entries_in(&self, zone: PanelZone) -> &'static [PanelZoneEntry] {
        match zone {
            PanelZone::Start => self.start,
            PanelZone::Center => self.center,
            PanelZone::End => self.end,
        }
    }
}
