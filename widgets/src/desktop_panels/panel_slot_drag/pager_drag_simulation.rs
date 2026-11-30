use corredo::drag_reorder::SlotHalf;
use iced::{Element, Event, Point, Settings, Size, mouse, window};
use iced_test::Simulator;
use sottomano_compositor_model::{
    compositor_test_windows::{unnamed_compositor_workspace, unplaced_compositor_window},
    compositor_window_facts::{
        ScrollingPosition, WindowFocus, WindowTitle, WindowWorkspace, WorkspaceActivity,
        WorkspaceOutput,
    },
    compositor_window_state::{
        CompositorWindow, CompositorWindowLayout, CompositorWindowState, CompositorWorkspace,
    },
};
use sottomano_system_readings::desktop_windows_apps::{
    terminal_emulator_windows::WindowProcesses, workspace_window_snapshot::Snapshot,
};

use crate::{
    desktop_panels::pointer_drag::{
        ActiveDrag, DragActivity, DragTarget, DragView, DraggedPanelSlot,
    },
    shell_theme::shell_layer_appearance::ShellLayer,
};

pub(crate) const SIMULATED_OUTPUT: &str = "simulated-output";
pub(crate) const SIMULATED_WORKSPACE_IDS: [u64; 3] = [1, 2, 3];
pub(crate) const SIMULATED_WINDOW_IDS: [u64; 3] = [10, 20, 30];
const SWEEP_STEP_PX: f32 = 2.0;
const SIMULATED_BAR_WIDTH_PX: f32 = 1024.0;

fn simulated_workspace(workspace_id: u64, active_workspace_id: u64) -> CompositorWorkspace {
    CompositorWorkspace {
        index: u8::try_from(workspace_id).expect("few simulated workspaces"),
        output: WorkspaceOutput::Assigned(SIMULATED_OUTPUT.to_owned()),
        activity: if workspace_id == active_workspace_id {
            WorkspaceActivity::Focused
        } else {
            WorkspaceActivity::Inactive
        },
        ..unnamed_compositor_workspace(workspace_id)
    }
}

fn simulated_tiled_window(column: usize, window_id: u64) -> CompositorWindow {
    let unplaced = unplaced_compositor_window(window_id);
    CompositorWindow {
        title: WindowTitle::Titled(format!("window {window_id}")),
        workspace: WindowWorkspace::OnWorkspace(SIMULATED_WORKSPACE_IDS[0]),
        focus: if column == 1 {
            WindowFocus::Focused
        } else {
            WindowFocus::Unfocused
        },
        layout: CompositorWindowLayout {
            scrolling_position: ScrollingPosition::Tile { column, tile: 1 },
            tile_size: (800.0, 900.0),
            window_size: (800, 900),
            ..unplaced.layout
        },
        ..unplaced
    }
}

pub(crate) fn three_workspaces_three_windows() -> Snapshot {
    three_workspaces_three_windows_on(SIMULATED_WORKSPACE_IDS[0])
}

pub(crate) fn three_workspaces_three_windows_on(active_workspace_id: u64) -> Snapshot {
    let compositor = CompositorWindowState::indexed_by_id(
        SIMULATED_WORKSPACE_IDS
            .map(|workspace_id| simulated_workspace(workspace_id, active_workspace_id)),
        SIMULATED_WINDOW_IDS
            .into_iter()
            .enumerate()
            .map(|(column_index, window_id)| simulated_tiled_window(column_index + 1, window_id)),
    );
    Snapshot::derive(&compositor, &WindowProcesses::default())
}

pub(crate) fn dragging_from_start(dragged_item: DraggedPanelSlot) -> DragView {
    DragView {
        drag: DragActivity::Dragging(ActiveDrag {
            item: dragged_item,
            surface: window::Id::unique(),
            cursor: Point::ORIGIN,
            from: 0,
            target: DragTarget::OwnList(0),
        }),
        ghost_frame: ShellLayer::Panels.default_appearance().frame,
    }
}

pub(crate) fn sweep_across_panel<Message>(
    pager_element: Element<'_, Message>,
    panel_height: f32,
) -> Vec<Message> {
    let mut simulated_panel = Simulator::with_size(
        Settings::default(),
        Size::new(SIMULATED_BAR_WIDTH_PX, panel_height),
        pager_element,
    );
    let sweep_height = panel_height / 2.0;
    let sweep_positions = (0..)
        .map(|step: u16| f32::from(step) * SWEEP_STEP_PX)
        .take_while(|sweep_x| *sweep_x < SIMULATED_BAR_WIDTH_PX)
        .map(|sweep_x| Point::new(sweep_x, sweep_height));
    for cursor_position in sweep_positions {
        simulated_panel.point_at(cursor_position);
        let _ = simulated_panel.simulate([Event::Mouse(mouse::Event::CursorMoved {
            position: cursor_position,
        })]);
    }
    simulated_panel.into_messages().collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PointedSlotHalf {
    pub(crate) position: usize,
    pub(crate) half: SlotHalf,
}

pub(crate) fn every_slot_half_in_turn(slot_count: usize) -> Vec<PointedSlotHalf> {
    (0..slot_count)
        .flat_map(|position| {
            [SlotHalf::Leading, SlotHalf::Trailing].map(|half| PointedSlotHalf { position, half })
        })
        .collect()
}
