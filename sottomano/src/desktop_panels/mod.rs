pub(crate) mod bottom_panel;
pub(crate) mod panel_bar_view;
pub(crate) mod panel_slot_drag;
pub(crate) mod top_panel;
pub(crate) mod window_list;
pub(crate) mod workspace_sidebar;

use sottomano_menus::group_menus::group_menu_state::GroupMenuTopic;
use sottomano_toml_config::screen_edges::Position;

use self::{
    PanelZoneEntry::{InlineWorkspaces, Menu, OutputWindows},
    bottom_panel::BOTTOM_PANEL,
    top_panel::TOP_PANEL,
};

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

    fn entries(&self) -> impl Iterator<Item = PanelZoneEntry> {
        [self.start, self.center, self.end]
            .into_iter()
            .flatten()
            .copied()
    }
}

pub(crate) fn all_panel_entries() -> impl Iterator<Item = PanelZoneEntry> {
    TOP_PANEL.entries().chain(BOTTOM_PANEL.entries())
}

pub(crate) fn composed_menu_topics() -> impl Iterator<Item = GroupMenuTopic> {
    all_panel_entries().filter_map(|entry| match entry {
        Menu(topic) => Some(topic),
        InlineWorkspaces | OutputWindows => None,
    })
}
