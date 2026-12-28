use sottomano_surfaces::menu_handles::menu_paths::{BottomZoneKey, ZonePath};
use sottomano_toml_config::screen_edges::Position;

use crate::desktop_panels::{
    PanelBarComposition,
    PanelZoneEntry::{InlineWorkspaces, OutputWindows, ZoneMenus},
};

pub(crate) const BOTTOM_PANEL: PanelBarComposition = PanelBarComposition {
    position: Position::Bottom,
    start: &[
        ZoneMenus(ZonePath::Bottom(BottomZoneKey::Start)),
        InlineWorkspaces,
    ],
    center: &[OutputWindows],
    end: &[ZoneMenus(ZonePath::Bottom(BottomZoneKey::End))],
};
