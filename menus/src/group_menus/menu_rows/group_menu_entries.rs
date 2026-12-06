use corredo::popovers::{MenuRowEmphasis, anchor_marker};
use iced::Element;
use sottomano_surfaces::glyph_icons::{
    glyph_button::glyph_button,
    phosphor::{Phosphor, Weight},
};

use crate::{
    group_indicators::group_events::GroupEvent,
    group_menus::{
        group_menu_state::{GroupMenuMessage, GroupMenuPin},
        group_menu_view::menu_event,
    },
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PinState {
    Pinned,
    Unpinned,
}

pub(crate) fn pin_toggle<'view>(
    entry: GroupMenuPin,
    pin_state: PinState,
    emphasis: MenuRowEmphasis,
    icon_size_px: f32,
) -> Element<'view, GroupEvent> {
    let pin_weight = match pin_state {
        PinState::Pinned => Weight::Fill,
        PinState::Unpinned => Weight::Regular,
    };
    anchor_marker(
        glyph_button(
            Phosphor::PushPin(pin_weight),
            icon_size_px,
            emphasis.text_color(),
            menu_event(GroupMenuMessage::TogglePin {
                entry: entry.clone(),
            }),
        ),
        entry,
    )
}
