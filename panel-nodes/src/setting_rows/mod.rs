use iced::Element;

use crate::group_indicators::node_tree::PinState;

pub mod setting_slider_row;
pub mod setting_switch_row;

pub fn pinned_view<'node, Message: 'node>(
    pin: PinState,
    view: impl FnOnce() -> Element<'node, Message>,
) -> Vec<Element<'node, Message>> {
    match pin {
        PinState::Pinned => vec![view()],
        PinState::Unpinned => Vec::new(),
    }
}
