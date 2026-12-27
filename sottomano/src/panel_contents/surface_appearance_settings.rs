use corredo::popovers::PopupEdgeClearance;
use sottomano_surfaces::hover_cards::hover_card_surfaces::HoverCardSurfaceStyle;

use crate::panel_contents::PanelContents;

impl PanelContents {
    #[must_use]
    pub fn hover_card_surface_style(&self) -> HoverCardSurfaceStyle {
        let settings = &self.panel_menus.bottom_start.settings;
        HoverCardSurfaceStyle {
            tooltip: settings.tooltips_group.layer.appearance(),
            menu: self.group_menus.appearance_group.layer.appearance(),
            edge_clearance: PopupEdgeClearance::FlushAgainstEdge,
            float_offset_px: settings.panels_group.float_offset_px(),
        }
    }
}
