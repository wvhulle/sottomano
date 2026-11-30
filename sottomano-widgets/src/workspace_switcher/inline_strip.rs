use iced::{Alignment, Element, Length, widget::Row};
use sottomano_desktop_sources::desktop_windows_apps::{
    configured_workspace_order::ConfiguredWorkspaces, workspace_window_snapshot,
};

use super::{
    WorkspacesMessage, dragged,
    empty_workspace_folding::{EmptyWorkspaceFolding, shown_workspaces},
    empty_workspaces_toggle, focused_by_wheel, order_restore,
    workspace_slot::{
        WorkspaceSlot, active_highlight_color, active_workspace_key, workspace_slot_key,
    },
};
use crate::desktop_panels::{
    panel_slot_drag::PanelSlotContext,
    pointer_drag::{PanelSlotList, reorderable_list::reorderable_list},
};

pub fn inline_view<'view>(
    compositor: &workspace_window_snapshot::Snapshot,
    output: &str,
    configured: Option<&ConfiguredWorkspaces>,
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
            .extend(order_restore(configured, workspaces, output, config, edge))
            .spacing(config.theme.spacing.item_gap)
            .height(Length::Fill)
            .align_y(Alignment::Center)
            .into(),
    )
}

#[cfg(test)]
mod tests {
    use sottomano_toml_config::{Config, screen_edges::Position};

    use super::inline_view;
    use crate::{
        background_runtime::clock::Clock,
        desktop_panels::{
            panel_slot_drag::{
                DragMessage, PanelSlotContext,
                pager_drag_simulation::{
                    PointedSlotHalf, SIMULATED_OUTPUT, SIMULATED_WORKSPACE_IDS,
                    dragging_from_start, every_slot_half_in_turn, sweep_across_panel,
                    three_workspaces_three_windows,
                },
            },
            pointer_drag::{DragEvent, DraggedPanelSlot, PanelSlotList},
        },
        shell_theme::shell_layer_appearance::ShellLayer,
        window_list::{WindowRowLayout, WindowTitleLength},
        workspace_switcher::{
            WorkspacesMessage,
            empty_workspace_folding::{EmptyWorkspaceFolding, EmptyWorkspaces},
        },
    };

    #[test]
    fn dragging_a_workspace_across_the_strip_points_at_each_slot_half_then_leaves() {
        let config = Config::default();
        let window_snapshot = three_workspaces_three_windows();
        let drag_view =
            dragging_from_start(DraggedPanelSlot::Workspace(SIMULATED_WORKSPACE_IDS[0]));
        let slot_context = PanelSlotContext {
            config: &config,
            edge: Position::Bottom,
            drag: drag_view,
            clock: Clock::real(),
            panel_corner_radius_px: 0.0,
            panel_float_offset_px: 0.0,
            compositor_window_gaps_px: 0.0,
            panel_frame_style: ShellLayer::Panels.default_appearance().frame,
            window_row_layout: WindowRowLayout::default(),
            window_title_length: WindowTitleLength::default(),
        };
        let pager_element = inline_view(
            &window_snapshot,
            SIMULATED_OUTPUT,
            None,
            &EmptyWorkspaceFolding::new(EmptyWorkspaces::Shown),
            slot_context,
        )
        .expect("three workspaces on the output");
        let drag_events: Vec<DragEvent<_>> =
            sweep_across_panel(pager_element, config.desktop_panels.height)
                .into_iter()
                .filter_map(|workspaces_message| match workspaces_message {
                    WorkspacesMessage::Drag(DragMessage::Pointer(drag_event)) => Some(drag_event),
                    _ => None,
                })
                .collect();
        let pointed_halves: Vec<PointedSlotHalf> = drag_events
            .iter()
            .filter_map(|drag_event| match drag_event {
                DragEvent::PointerOverSlot { position, half, .. } => Some(PointedSlotHalf {
                    position: *position,
                    half: *half,
                }),
                _ => None,
            })
            .collect();
        assert_eq!(pointed_halves, every_slot_half_in_turn(3));
        assert!(matches!(
            drag_events.last(),
            Some(DragEvent::LeftList(PanelSlotList::Workspaces))
        ));
    }
}
