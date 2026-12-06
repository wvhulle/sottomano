use corredo::popovers::PopupEdgeClearance;
use sottomano_surfaces::hover_cards::hover_card_surfaces::HoverCardSurfaceStyle;

use crate::panel_contents::PanelContents;

impl PanelContents {
    #[must_use]
    pub fn hover_card_surface_style(&self) -> HoverCardSurfaceStyle {
        let settings = &self.panel_menus.bottom_start.settings;
        HoverCardSurfaceStyle {
            tooltip: settings.tooltip_settings_group.layer.appearance(),
            menu: self.group_menus.layer.appearance(),
            edge_clearance: PopupEdgeClearance::FlushAgainstEdge,
            float_offset_px: settings.panel_settings_group.float_offset_px(),
        }
    }
}
