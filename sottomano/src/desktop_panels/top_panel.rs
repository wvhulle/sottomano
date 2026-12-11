use sottomano_panel_nodes::group_menus::group_menu_state::GroupMenuTopic;
use sottomano_toml_config::screen_edges::Position;

use crate::desktop_panels::{PanelBarComposition, PanelZoneEntry::Menu};

pub(crate) const TOP_PANEL: PanelBarComposition = PanelBarComposition {
    position: Position::Top,
    start: &[
        Menu(GroupMenuTopic::Hardware),
        Menu(GroupMenuTopic::Storage),
        Menu(GroupMenuTopic::Network),
        Menu(GroupMenuTopic::WindowMenuBar),
    ],
    center: &[Menu(GroupMenuTopic::Agenda)],
    end: &[
        Menu(GroupMenuTopic::Display),
        Menu(GroupMenuTopic::Media),
        Menu(GroupMenuTopic::Gaming),
        Menu(GroupMenuTopic::Home),
        Menu(GroupMenuTopic::SessionPower),
    ],
};
