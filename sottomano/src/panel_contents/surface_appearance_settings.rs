use corredo::popovers::PopupEdgeClearance;
use sottomano_surfaces::hover_cards::hover_card_surfaces::HoverCardSurfaceStyle;

use crate::panel_contents::PanelContents;

impl PanelContents {
    #[must_use]
    pub fn hover_card_surface_style(&self) -> HoverCardSurfaceStyle {
        let settings = &self.panel_menus.shared_state.shell_settings;
        HoverCardSurfaceStyle {
            tooltip: settings.tooltips.appearance(),
            menu: self.group_menus.appearance_group.layer.appearance(),
            edge_clearance: PopupEdgeClearance::FlushAgainstEdge,
            float_offset_px: settings.panels.float_offset_px(),
        }
    }
}
