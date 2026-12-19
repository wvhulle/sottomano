use corredo::theming::FrameStyle;
use sottomano_compositor_model::{
    compositor_ids::{WindowId, WorkspaceId},
    compositor_window_facts::WorkspaceActivity,
};
use sottomano_toml_config::{Config, screen_edges::Position};

use crate::{
    background_runtime::clock::Clock,
    desktop_panels::{
        pointer_drag,
        pointer_drag::{DragActivity, DragEvent, DragView, DraggedPanelSlot, ForeignHover},
    },
};

#[derive(Debug, Clone, Copy)]
pub enum SlotClick {
    Workspace {
        id: WorkspaceId,
        activity: WorkspaceActivity,
    },
    FocusWindow(WindowId),
    MaximizeColumn,
}

pub type SlotPress = pointer_drag::SlotPress<SlotClick>;
pub type SlotDragEvent = DragEvent<SlotClick>;

#[derive(Clone, Copy)]
pub struct PanelSlotContext<'config> {
    pub config: &'config Config,
    pub edge: Position,
    pub drag: DragView,
    pub clock: Clock,
    pub panel_corner_radius_px: f32,
    pub panel_float_offset_px: f32,
    pub compositor_window_gaps_px: f32,
    pub panel_frame_style: FrameStyle,
}

#[derive(Debug, Clone, Copy)]
pub enum DragMessage {
    Pointer(SlotDragEvent),
    HoverSpringLoaded(ForeignHover),
}

#[must_use]
pub fn window_source_workspace(drag: &DragView) -> Option<WorkspaceId> {
    let DragActivity::Dragging(active_drag) = drag.drag else {
        return None;
    };
    match active_drag.item {
        DraggedPanelSlot::Window { workspace, .. } => Some(workspace),
        DraggedPanelSlot::Workspace(_) => None,
    }
}

#[must_use]
pub fn window_arrival_on(drag: &DragView, workspace: WorkspaceId) -> WindowArrival {
    let DragActivity::Dragging(active_drag) = drag.drag else {
        return WindowArrival::NotAwaited;
    };
    let DraggedPanelSlot::Window { window, .. } = active_drag.item else {
        return WindowArrival::NotAwaited;
    };
    if drag
        .hovers(DraggedPanelSlot::Workspace(workspace))
        .is_some()
    {
        WindowArrival::Awaited { window }
    } else {
        WindowArrival::NotAwaited
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowArrival {
    Awaited { window: WindowId },
    NotAwaited,
}
