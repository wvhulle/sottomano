use corredo::{
    popovers::MenuRow,
    press_actions::{Gesture, MouseGesture, flat_button},
    theming::text_color,
};
use iced::{
    Element,
    widget::{button, mouse_area},
};

use crate::group_indicators::{
    indicator_group_content::GroupEvent, indicator_group_interaction::IndicatorGroupInteraction,
};

pub(crate) type RowGesture = Gesture<IndicatorGroupInteraction>;

pub(crate) fn menu_row_pressed_by<'view>(
    row: MenuRow<'view, GroupEvent>,
    gestures: &[RowGesture],
) -> MenuRow<'view, GroupEvent> {
    gestures.iter().fold(row, |row, gesture| {
        let event = GroupEvent::Interaction(gesture.handler.clone());
        match gesture.gesture {
            MouseGesture::LeftClick => row.on_press(event),
            MouseGesture::MiddleClick => row.on_middle_press(event),
            MouseGesture::RightClick => row.on_right_press(event),
            MouseGesture::Scroll => row,
        }
    })
}

pub(crate) fn panel_element_pressed_by<'view>(
    element: Element<'view, GroupEvent>,
    gestures: &[RowGesture],
) -> Element<'view, GroupEvent> {
    gestures.iter().fold(element, |element, gesture| {
        let event = GroupEvent::Interaction(gesture.handler.clone());
        match gesture.gesture {
            MouseGesture::LeftClick => button(element)
                .padding(0)
                .style(flat_button(text_color))
                .on_press(event)
                .into(),
            MouseGesture::MiddleClick => mouse_area(element).on_middle_press(event).into(),
            MouseGesture::RightClick => mouse_area(element).on_right_press(event).into(),
            MouseGesture::Scroll => element,
        }
    })
}
