use corredo::popovers::{MenuRowEmphasis, anchor_marker};
use iced::{Element, widget::Space};
use sottomano_surfaces::{
    glyph_icons::{
        glyph_button::glyph_button,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::hover_card_body::hover_card_source_delivery::AlertWatch,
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
    let (pin_weight, pin_color) = match pin_state {
        PinState::Pinned => (Weight::Fill, emphasis.text_color()),
        PinState::Unpinned => (Weight::Regular, emphasis.secondary_glyph_color()),
    };
    anchor_marker(
        glyph_button(
            Phosphor::PushPin(pin_weight),
            icon_size_px,
            pin_color,
            menu_event(GroupMenuMessage::TogglePin {
                entry: entry.clone(),
            }),
        ),
        entry,
    )
}

pub(crate) fn bell_toggle<'view>(
    entry: GroupMenuPin,
    watch: AlertWatch,
    emphasis: MenuRowEmphasis,
    icon_size_px: f32,
) -> Element<'view, GroupEvent> {
    let (bell_glyph, bell_color) = match watch {
        AlertWatch::Watched => (Phosphor::BellRinging(Weight::Fill), emphasis.text_color()),
        AlertWatch::Unwatched => (
            Phosphor::Bell(Weight::Regular),
            emphasis.secondary_glyph_color(),
        ),
    };
    glyph_button(
        bell_glyph,
        icon_size_px,
        bell_color,
        menu_event(GroupMenuMessage::SetWatch {
            entry,
            watch: watch.toggled(),
        }),
    )
}

pub(crate) fn empty_toggle_slot<'view>(icon_size_px: f32) -> Element<'view, GroupEvent> {
    Space::new().width(icon_size_px).height(icon_size_px).into()
}
