use corredo::{
    press_actions::{Gesture, MouseGesture, flat_button},
    theming::text_color,
};
use iced::{
    Element,
    widget::{button, mouse_area},
};

pub fn panel_element_pressed_by<'view, Message: Clone + 'view>(
    element: Element<'view, Message>,
    gestures: &[Gesture<Message>],
) -> Element<'view, Message> {
    gestures.iter().fold(element, |element, gesture| {
        let message = gesture.handler.clone();
        match gesture.gesture {
            MouseGesture::LeftClick => button(element)
                .padding(0)
                .style(flat_button(text_color))
                .on_press(message)
                .into(),
            MouseGesture::MiddleClick => mouse_area(element).on_middle_press(message).into(),
            MouseGesture::RightClick => mouse_area(element).on_right_press(message).into(),
            MouseGesture::Scroll => element,
        }
    })
}
