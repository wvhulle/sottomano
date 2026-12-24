use corredo::press_actions::{Gesture, MouseGesture};
use iced::{Element, mouse::Interaction, widget::mouse_area};

pub fn panel_element_pressed_by<'view, Message: Clone + 'view>(
    element: Element<'view, Message>,
    gestures: &[Gesture<Message>],
    cursor: Interaction,
) -> Element<'view, Message> {
    gestures
        .iter()
        .fold(mouse_area(element), |area, gesture| {
            let message = gesture.handler.clone();
            match gesture.gesture {
                MouseGesture::LeftClick => area.on_release(message),
                MouseGesture::MiddleClick => area.on_middle_press(message),
                MouseGesture::RightClick => area.on_right_press(message),
                MouseGesture::Scroll => area,
            }
        })
        .interaction(cursor)
        .into()
}
