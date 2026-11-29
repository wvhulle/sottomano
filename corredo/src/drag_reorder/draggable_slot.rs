use iced::{
    Element, mouse,
    widget::{MouseArea, mouse_area},
};

use crate::{
    drag_reorder::{
        DragActivity, DragEvent, DragView, SlotPress,
        slot_half_sensor::{HalfReporting, SlotHalf, SlotHalfSensor},
    },
    orientation::Axis,
};

pub fn draggable_slot<
    'view,
    Message: Clone + 'view,
    SlotId: Copy + PartialEq,
    ListId,
    ClickPayload: Copy,
>(
    content: impl Into<Element<'view, Message>>,
    press: SlotPress<SlotId, ClickPayload>,
    hover_reorder: HoverReorder,
    running_axis: Axis,
    drag: &DragView<SlotId>,
    on_drag: impl Fn(DragEvent<SlotId, ListId, ClickPayload>) -> Message,
) -> MouseArea<'view, Message> {
    let pointed_half = |half| DragEvent::PointerOverSlot {
        item: press.item,
        position: press.position,
        half,
    };
    let reporting = match (drag.drag, hover_reorder) {
        (DragActivity::Dragging(_), HoverReorder::ReordersOnHover) => HalfReporting::Reporting {
            leading: on_drag(pointed_half(SlotHalf::Leading)),
            trailing: on_drag(pointed_half(SlotHalf::Trailing)),
        },
        (DragActivity::Dragging(_), HoverReorder::StaysOnHover) | (DragActivity::Idle, _) => {
            HalfReporting::Silent
        }
    };
    mouse_area(SlotHalfSensor::new(
        content.into(),
        press.position,
        running_axis,
        reporting,
    ))
    .interaction(match drag.drag {
        DragActivity::Dragging(_) => mouse::Interaction::Grabbing,
        DragActivity::Idle => mouse::Interaction::Pointer,
    })
    .on_press(on_drag(DragEvent::Pressed(press)))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HoverReorder {
    ReordersOnHover,
    StaysOnHover,
}
