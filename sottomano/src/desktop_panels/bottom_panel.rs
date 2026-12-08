use sottomano_panel_nodes::group_menus::group_menu_state::GroupMenuTopic;
use sottomano_toml_config::screen_edges::Position;

use crate::desktop_panels::{
    PanelBarComposition,
    PanelZoneEntry::{InlineWorkspaces, Menu, OutputWindows},
};

pub(crate) const BOTTOM_PANEL: PanelBarComposition = PanelBarComposition {
    position: Position::Bottom,
    start: &[
        Menu(GroupMenuTopic::Applications),
        Menu(GroupMenuTopic::Settings),
        InlineWorkspaces,
    ],
    center: &[OutputWindows],
    end: &[
        Menu(GroupMenuTopic::Virtualization),
        Menu(GroupMenuTopic::Services),
        Menu(GroupMenuTopic::Session),
    ],
};
