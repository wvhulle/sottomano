pub(crate) mod bottom_panel;
pub(crate) mod panel_bar_view;
pub(crate) mod panel_slot_drag;
pub(crate) mod top_panel;
pub(crate) mod window_list;
pub(crate) mod workspace_sidebar;

use sottomano_surfaces::menu_handles::menu_paths::ZonePath;
use sottomano_toml_config::screen_edges::Position;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PanelZoneEntry {
    ZoneMenus(ZonePath),
    TopMenuHandles,
    InlineWorkspaces,
    OutputWindows,
}

pub(crate) struct PanelBarComposition {
    pub position: Position,
    pub(crate) start: &'static [PanelZoneEntry],
    pub(crate) center: &'static [PanelZoneEntry],
    pub(crate) end: &'static [PanelZoneEntry],
}
