use corredo::transitions::MotionState;
use iced::{
    Element,
    widget::{Column, container},
    window::Id,
};
use sottomano_compositor_model::compositor_backend::CompositorBackend;
use sottomano_panel_nodes::edge_layer_behaviour::EdgeRestingForm;
use sottomano_surfaces::{
    desktop_panels::{
        panel_frame::{inward_outlined_sides, panel_frame},
        region_reporter::{PointerInput, RegionRoles, region_reporter},
    },
    workspace_switcher::{
        sidebar_column::{self, SidebarForm},
        switcher_state::WorkspacesPlacement,
    },
};
use sottomano_toml_config::screen_edges::Position;

use crate::{
    desktop_shell::DesktopShell, screen_outputs::edge_reveal::EdgeShowing,
    shell_message::ShellInteraction,
};

impl<Backend: CompositorBackend> DesktopShell<Backend> {
    pub(crate) fn workspace_sidebar<'view>(
        &'view self,
        window: Id,
        output: &str,
        slide_motion: MotionState,
    ) -> Element<'view, ShellInteraction> {
        let sidebar = self
            .panel_contents
            .panel_menus
            .bottom_start
            .settings
            .shell_settings
            .sidebar
            .appearance();
        let frame_style = sidebar.frame;
        let outlined_sides = inward_outlined_sides(Position::Left).all_when_floating(
            self.panel_contents
                .panel_menus
                .bottom_start
                .settings
                .shell_settings
                .panels
                .float_offset_px(),
        );
        let resting_form = self
            .edge_layer_behaviours()
            .edge(Position::Left)
            .resting_form;
        let showing = self.edge_showing(window, Position::Left);
        let sidebar_form = match (resting_form, showing) {
            (EdgeRestingForm::Compact, EdgeShowing::Resting) => SidebarForm::Compact,
            (EdgeRestingForm::Shown | EdgeRestingForm::Hidden, _)
            | (EdgeRestingForm::Compact, EdgeShowing::Full) => SidebarForm::Named,
        };
        let framed_workspaces = (self.workspace_switcher.placement == WorkspacesPlacement::Sidebar)
            .then_some(&self.window_snapshot)
            .and_then(|snapshot| {
                sidebar_column::vertical_view(
                    snapshot,
                    output,
                    &self.workspace_switcher.configured_order,
                    &self.workspace_switcher.empty_workspace_folding,
                    frame_style.drawn_corners(outlined_sides),
                    self.panel_slot_context(Position::Left),
                    sidebar_form,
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
        let reporter = region_reporter(
            Column::with_children(framed_workspaces),
            RegionRoles {
                pointer_input: PointerInput::Accepted,
                ..RegionRoles::default()
            },
        );
        match (resting_form, showing, slide_motion) {
            (EdgeRestingForm::Shown, _, _) | (_, EdgeShowing::Resting, MotionState::Settled) => {
                reporter
                    .on_width_change(move |width| ShellInteraction::SidebarWidthChanged {
                        window,
                        width,
                    })
                    .into()
            }
            (
                EdgeRestingForm::Compact | EdgeRestingForm::Hidden,
                EdgeShowing::Resting,
                MotionState::Moving,
            ) => reporter.awaiting_settled_width().into(),
            (EdgeRestingForm::Compact | EdgeRestingForm::Hidden, EdgeShowing::Full, _) => {
                reporter.into()
            }
        }
    }
}
