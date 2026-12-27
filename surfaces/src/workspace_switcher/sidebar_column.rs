use core::time::Duration;

use corredo::{
    drag_reorder::ListEndCorners,
    orientation::Axis,
    transitions::{eased_animation, reveal, transition},
};
use iced::{
    Alignment, Animation, Element, Padding,
    animation::Easing,
    border::Radius,
    widget::{Column, container},
};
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

#[must_use]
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
    let workspace_list = |list_corners: Radius| -> Element<'view, WorkspacesMessage> {
        let end_corners = ListEndCorners::new(order.len(), list_corners);
        let rows = order
            .iter()
            .enumerate()
            .map(|(position_in_panel, workspace)| {
                let workspace_slot =
                    WorkspaceSlot::new(workspace, compositor, position_in_panel, slot_context);
                (
                    workspace_slot.key(),
                    workspace_slot
                        .sidebar_view(end_corners.radius_at(position_in_panel), sidebar_form),
                )
            });
        let pager = reorderable_list(rows, Position::Left, config)
            .frame_corners(list_corners)
            .draggable(PanelSlotList::Workspaces, &drag, dragged)
            .on_wheel_select(focused_by_wheel);
        match active_workspace_key(&order) {
            Some(active_key) => pager
                .highlight(active_key, active_highlight_color(&order))
                .into(),
            None => pager.into(),
        }
    };
    let restore_glyph = order_restore(configured_order, workspaces, output, config, Position::Left);
    let unused_toggle = empty_workspaces_toggle(
        compositor,
        output,
        empty_workspace_folding,
        config,
        Position::Left,
    );
    let list_corners = match sidebar_form {
        SidebarForm::Compact => frame_corners,
        SidebarForm::Named => {
            let corners_below_restore = match &restore_glyph {
                Some(_) => Radius {
                    top_left: 0.0,
                    top_right: 0.0,
                    ..frame_corners
                },
                None => frame_corners,
            };
            match &unused_toggle {
                Some(_) => Radius {
                    bottom_left: 0.0,
                    bottom_right: 0.0,
                    ..corners_below_restore
                },
                None => corners_below_restore,
            }
        }
    };
    let item_gap = config.theme.spacing.item_gap;
    let morph_duration = config.theme.transition_duration;
    Some(
        Column::new()
            .extend(restore_glyph.map(|restore_glyph| {
                revealed_when_named(
                    restore_glyph,
                    sidebar_form,
                    Padding::ZERO.bottom(item_gap),
                    morph_duration,
                )
            }))
            .push(workspace_list(list_corners))
            .extend(unused_toggle.map(|unused_toggle| {
                revealed_when_named(
                    unused_toggle,
                    sidebar_form,
                    Padding::ZERO.top(item_gap),
                    morph_duration,
                )
            }))
            .align_x(Alignment::Center)
            .into(),
    )
}

fn revealed_when_named<'view>(
    glyph_slot: impl Fn() -> Element<'view, WorkspacesMessage> + 'view,
    sidebar_form: SidebarForm,
    gap_toward_list: Padding,
    morph_duration: Duration,
) -> Element<'view, WorkspacesMessage> {
    let named = sidebar_form == SidebarForm::Named;
    transition(
        named,
        move || eased_animation(named, morph_duration).easing(Easing::EaseInOutCubic),
        move |animation: &Animation<bool>, now| -> Element<'view, WorkspacesMessage> {
            reveal(
                container(glyph_slot()).padding(gap_toward_list),
                animation.interpolate(0.0, 1.0, now),
                Axis::Vertical,
            )
            .into()
        },
    )
    .into()
}
