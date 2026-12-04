pub mod reorderable_list;

use std::{fmt::Debug, hash::Hash};

use corredo::drag_reorder as generic_drag;
use iced::time::Instant;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DraggedPanelSlot {
    Workspace(u64),
    Window { window: u64, workspace: u64 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PanelSlotList {
    Workspaces,
    Windows,
}

impl DraggedPanelSlot {
    fn list(self) -> PanelSlotList {
        match self {
            DraggedPanelSlot::Workspace(_) => PanelSlotList::Workspaces,
            DraggedPanelSlot::Window { .. } => PanelSlotList::Windows,
        }
    }
}

pub type SlotPress<Click> = generic_drag::SlotPress<DraggedPanelSlot, Click>;
pub type PointerDrag<Click> = generic_drag::PointerDrag<DraggedPanelSlot, Click>;
pub type ActiveDrag = generic_drag::ActiveDrag<DraggedPanelSlot>;
pub type DragTarget = generic_drag::DragTarget<DraggedPanelSlot>;
pub type ForeignHover = generic_drag::ForeignHover<DraggedPanelSlot>;
pub type DragEvent<Click> = generic_drag::DragEvent<DraggedPanelSlot, PanelSlotList, Click>;
pub type DragOutcome<Click> = generic_drag::DragOutcome<DraggedPanelSlot, Click>;
pub type DragTransition<Click> = generic_drag::DragTransition<DraggedPanelSlot, Click>;
pub type DragView = generic_drag::DragView<DraggedPanelSlot>;
pub type DragActivity = generic_drag::DragActivity<DraggedPanelSlot>;

pub fn advance<Click: Copy>(
    drag: PointerDrag<Click>,
    event: DragEvent<Click>,
    now: Instant,
) -> DragTransition<Click> {
    generic_drag::advance_drag(drag, event, now, DraggedPanelSlot::list)
}
