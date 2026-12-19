use iced::{Alignment, Element, Length, widget::Row};
use sottomano_system_readings::desktop_windows_apps::workspace_window_snapshot;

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

pub fn inline_view<'view>(
    compositor: &workspace_window_snapshot::Snapshot,
    output: &str,
    configured_order: &ConfiguredWorkspaceOrder,
    empty_workspace_folding: &EmptyWorkspaceFolding,
    slot_context: PanelSlotContext<'_>,
) -> Option<Element<'view, WorkspacesMessage>> {
    let PanelSlotContext {
        config, edge, drag, ..
    } = slot_context;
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
    let slots = order
        .iter()
        .enumerate()
        .map(|(position_in_panel, workspace)| {
            let workspace_slot =
                WorkspaceSlot::new(workspace, compositor, position_in_panel, slot_context);
            (workspace_slot.key(), workspace_slot.inline_view())
        });
    let pager = reorderable_list(slots, edge, config)
        .draggable(PanelSlotList::Workspaces, &drag, dragged)
        .on_wheel_select(focused_by_wheel);
    let pager = match active_workspace_key(&order) {
        Some(active_key) => pager.highlight(active_key, active_highlight_color(&order)),
        None => pager,
    };
    Some(
        Row::new()
            .push(pager)
            .extend(empty_workspaces_toggle(
                compositor,
                output,
                empty_workspace_folding,
                config,
                edge,
            ))
            .extend(order_restore(
                configured_order,
                workspaces,
                output,
                config,
                edge,
            ))
            .spacing(config.theme.spacing.item_gap)
            .height(Length::Fill)
            .align_y(Alignment::Center)
            .into(),
    )
}
