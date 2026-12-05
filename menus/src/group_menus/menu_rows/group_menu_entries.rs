use corredo::{
    popovers::{MenuRowContent, MenuRowEmphasis, anchor_marker},
    theming::{primary_color, primary_weak_text_color},
};
use iced::{Color, Element, Theme};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        glyph_button::glyph_button,
        phosphor::{Phosphor, Weight},
    },
    indicator_group_identity::{IndicatorGroupIdentity, IndicatorGroupTitle},
};
use sottomano_toml_config::Config;

use crate::{
    group_indicators::{group_indicator::GroupIndicator, indicator_group_content::GroupEvent},
    group_menus::{
        group_menu_state::{GroupMenuMessage, GroupMenuPin},
        group_menu_view::menu_event,
    },
};

pub(crate) fn group_header<'view>(
    group_title: &IndicatorGroupTitle,
    headline_indicator: &GroupIndicator<'view>,
    group_identity: &IndicatorGroupIdentity,
    config: &'view Config,
    clock: Clock,
    emphasis: MenuRowEmphasis,
    pin_state: PinState,
) -> MenuRowContent<'view, GroupEvent> {
    MenuRowContent::new(group_title.to_string())
        .icon(headline_indicator.menu_icon(config))
        .value(headline_indicator.menu_value(config, clock))
        .trailing([pin_toggle(
            GroupMenuPin::Group(group_identity.clone()),
            pin_state,
            emphasis,
            config.theme.font.icon_size_px,
        )])
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PinState {
    Pinned,
    Unpinned,
}

pub(crate) fn pinned_color(emphasis: MenuRowEmphasis) -> fn(&Theme) -> Color {
    match emphasis {
        MenuRowEmphasis::Selected => primary_weak_text_color,
        MenuRowEmphasis::Plain | MenuRowEmphasis::Opened | MenuRowEmphasis::Unavailable => {
            primary_color
        }
    }
}

pub(crate) fn pin_toggle<'view>(
    entry: GroupMenuPin,
    pin_state: PinState,
    emphasis: MenuRowEmphasis,
    icon_size_px: f32,
) -> Element<'view, GroupEvent> {
    let (glyph, color) = match pin_state {
        PinState::Pinned => (Phosphor::PushPin(Weight::Fill), pinned_color(emphasis)),
        PinState::Unpinned => (
            Phosphor::PushPin(Weight::Regular),
            emphasis.secondary_glyph_color(),
        ),
    };
    anchor_marker(
        glyph_button(
            glyph,
            icon_size_px,
            color,
            menu_event(GroupMenuMessage::TogglePin {
                entry: entry.clone(),
            }),
        ),
        entry,
    )
}
