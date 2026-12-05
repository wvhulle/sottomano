use corredo::popovers::{MenuRowContent, MenuRowEmphasis, anchor_marker};
use iced::Element;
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
) -> MenuRowContent<'view, GroupEvent> {
    MenuRowContent::new(group_title.to_string())
        .icon(headline_indicator.menu_icon(config))
        .value(headline_indicator.menu_value(config, clock))
        .trailing([group_pin(group_identity, config, emphasis)])
}

fn group_pin<'view>(
    group_identity: &IndicatorGroupIdentity,
    config: &Config,
    emphasis: MenuRowEmphasis,
) -> Element<'view, GroupEvent> {
    let pinned_entry = GroupMenuPin::Group(group_identity.clone());
    anchor_marker(
        glyph_button(
            Phosphor::PushPin(Weight::Regular),
            config.theme.font.icon_size_px,
            emphasis.secondary_glyph_color(),
            menu_event(GroupMenuMessage::TogglePin {
                entry: pinned_entry.clone(),
            }),
        ),
        pinned_entry,
    )
}
