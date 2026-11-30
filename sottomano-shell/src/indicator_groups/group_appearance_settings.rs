use corredo::popovers::PopupEdgeClearance;
use sottomano_compositor_model::compositor_window_state::CompositorWindowState;
use sottomano_toml_config::Config;
use sottomano_widgets::{
    background_runtime::clock::Clock, hover_cards::hover_card_surfaces::HoverCardSurfaceStyle,
    notification_toasts::ToastContext,
};

use crate::indicator_groups::ShellIndicatorGroups;

impl ShellIndicatorGroups {
    #[must_use]
    pub fn hover_card_surface_style(&self) -> HoverCardSurfaceStyle {
        let settings = &self.panel_menus.settings;
        HoverCardSurfaceStyle {
            tooltip: settings.tooltip_settings_group.layer.appearance(),
            menu: self.group_menus.layer.appearance(),
            edge_clearance: PopupEdgeClearance::FlushAgainstEdge,
            float_offset_px: settings.panel_settings_group.float_offset_px(),
        }
    }

    #[must_use]
    pub fn toast_context<'shell>(
        &self,
        compositor: &CompositorWindowState,
        config: &'shell Config,
        clock: Clock,
    ) -> ToastContext<'shell> {
        ToastContext::new(
            compositor,
            config,
            self.panel_menus.notification_settings(),
            self.panel_menus.agenda.quiet_schedule_group.phase,
            clock,
        )
    }
}
