use corredo::drag_reorder::ListEndCorners;
use iced::{Alignment, Element, border::Radius, widget::Column};
use sottomano_system_readings::desktop_windows_apps::workspace_window_snapshot;
use sottomano_toml_config::screen_edges::Position;

use super::{
    WorkspacesMessage, dragged,
    empty_workspace_folding::{EmptyWorkspaceFolding, shown_workspaces},
    empty_workspaces_toggle, focused_by_wheel, order_restore,
    workspace_slot::{
        WorkspaceSlot, active_highlight_color, active_workspace_key, workspace_slot_key,
    },
};
use crate::{
    desktop_panels::{
        panel_slot_drag::PanelSlotContext,
        pointer_drag::{PanelSlotList, reorderable_list::reorderable_list},
    },
    workspace_switcher::switcher_state::ConfiguredWorkspaceOrder,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SidebarForm {
    Named,
    Compact,
}

pub fn vertical_view<'view>(
    compositor: &workspace_window_snapshot::Snapshot,
    output: &str,
    configured_order: &ConfiguredWorkspaceOrder,
    empty_workspace_folding: &EmptyWorkspaceFolding,
    frame_corners: Radius,
    slot_context: PanelSlotContext<'_>,
    sidebar_form: SidebarForm,
) -> Option<Element<'view, WorkspacesMessage>> {
    let slot_context = PanelSlotContext {
        edge: Position::Left,
        ..slot_context
    };
    let PanelSlotContext { config, drag, .. } = slot_context;
    let workspaces = compositor.workspaces_for_output(output);
    if workspaces.is_empty() {
        return None;
    }
    let shown = shown_workspaces(compositor, output, empty_workspace_folding);
    let order: Vec<_> = drag
        .previewed(&shown, |workspace| workspace_slot_key(workspace))
        .into_iter()
        .copied()
        .collect();
    let end_corners = ListEndCorners::new(order.len(), frame_corners);
    let rows = order
        .iter()
        .enumerate()
        .map(|(position_in_panel, workspace)| {
            let workspace_slot =
                WorkspaceSlot::new(workspace, compositor, position_in_panel, slot_context);
            (
                workspace_slot.key(),
                workspace_slot.sidebar_view(end_corners.radius_at(position_in_panel), sidebar_form),
            )
        });
    let pager = reorderable_list(rows, Position::Left, config)
        .frame_corners(frame_corners)
        .draggable(PanelSlotList::Workspaces, &drag, dragged)
        .on_wheel_select(focused_by_wheel);
    let pager = match active_workspace_key(&order) {
        Some(active_key) => pager.highlight(active_key, active_highlight_color(&order)),
        None => pager,
    };
    let workspace_column = Column::new()
        .extend(order_restore(
            configured_order,
            workspaces,
            output,
            config,
            Position::Left,
        ))
        .push(pager)
        .extend(empty_workspaces_toggle(
            compositor,
            output,
            empty_workspace_folding,
            config,
            Position::Left,
        ))
        .spacing(config.theme.spacing.item_gap)
        .align_x(Alignment::Center);
    Some(workspace_column.into())
}
