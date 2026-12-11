use iced::{
    Element,
    widget::{Column, container},
    window::Id,
};
use sottomano_compositor_model::compositor_backend::CompositorBackend;
use sottomano_surfaces::{
    desktop_panels::{
        panel_frame::{inward_outlined_sides, panel_frame},
        region_reporter::{PointerInput, RegionRoles, region_reporter},
    },
    workspace_switcher::{sidebar_column, switcher_state::WorkspacesPlacement},
};
use sottomano_toml_config::screen_edges::Position;

use crate::{desktop_shell::DesktopShell, shell_message::ShellInteraction};

impl<Backend: CompositorBackend> DesktopShell<Backend> {
    pub(crate) fn workspace_sidebar<'view>(
        &'view self,
        window: Id,
        output: &str,
    ) -> Element<'view, ShellInteraction> {
        let sidebar = self
            .panel_contents
            .panel_menus
            .bottom_start
            .settings
            .sidebar_settings_group
            .layer
            .appearance();
        let frame_style = sidebar.frame;
        let outlined_sides = inward_outlined_sides(Position::Left).all_when_floating(
            self.panel_contents
                .panel_menus
                .bottom_start
                .settings
                .panel_settings_group
                .float_offset_px(),
        );
        let framed_workspaces = (self.workspace_switcher.placement == WorkspacesPlacement::Sidebar)
            .then_some(&self.window_snapshot)
            .and_then(|snapshot| {
                sidebar_column::vertical_view(
                    snapshot,
                    output,
                    self.workspace_switcher.configured_order.read_order(),
                    &self.workspace_switcher.empty_workspace_folding,
                    frame_style.drawn_corners(outlined_sides),
                    self.panel_slot_context(Position::Left),
                )
            })
            .map(|workspaces| {
                panel_frame(
                    container(workspaces.map(ShellInteraction::from)),
                    frame_style,
                    self.config.theme.line_widths.outlines_and_dividers,
                )
                .outlined_sides(outlined_sides)
                .backdrop_blur(sidebar.backdrop_blur)
                .into()
            });
        region_reporter(
            Column::with_children(framed_workspaces),
            RegionRoles {
                pointer_input: PointerInput::Accepted,
                ..RegionRoles::default()
            },
        )
        .on_width_change(move |width| ShellInteraction::SidebarWidthChanged { window, width })
        .into()
    }
}
