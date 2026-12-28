use sottomano_surfaces::menu_handles::menu_paths::{TopZoneKey, ZonePath};
use sottomano_toml_config::screen_edges::Position;

use crate::desktop_panels::{
    PanelBarComposition,
    PanelZoneEntry::{TopMenuHandles, ZoneMenus},
};

pub(crate) const TOP_PANEL: PanelBarComposition = PanelBarComposition {
    position: Position::Top,
    start: &[ZoneMenus(ZonePath::Top(TopZoneKey::Start)), TopMenuHandles],
    center: &[ZoneMenus(ZonePath::Top(TopZoneKey::Center))],
    end: &[ZoneMenus(ZonePath::Top(TopZoneKey::End))],
};
