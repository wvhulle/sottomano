use std::collections::HashMap;

use corredo::{
    popovers::{
        BesideRow, CaretPointing, CascadeOrientation, MenuEntry, MenuSubmenu, NestedMenuAction,
        NestedMenuPresentation, NestedMenuState, NestedMenuStyle, NestedMenuSurfaces,
        NotchedPanelRegions, SubmenuConnector, nested_menu,
    },
    selection_scroll::ScrollPacing,
    theming::FrameStyle,
};
use iced::{Color, Element, Theme};
use sottomano_shell_themes::layer_appearance::LayerAppearance;
use sottomano_surfaces::{
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    menu_handles::node_key::NodeKey,
    shell_theme::menu_row_metrics::menu_metrics,
};
use sottomano_toml_config::Config;

use crate::{
    group_indicators::node_tree::CascadeGroup,
    group_menus::cascading_layout::menu_satellite_regions::{SatelliteBlur, satellite_regions},
};

#[derive(Debug, Clone, Copy)]
pub struct MenuFrames {
    pub submenu_frame: FrameStyle,
    pub side_card_frame: FrameStyle,
}

#[must_use]
pub fn menu_style(
    config: &Config,
    frames: MenuFrames,
    submenu_connector: SubmenuConnector,
) -> NestedMenuStyle {
    NestedMenuStyle {
        submenu_frame: frames.submenu_frame,
        side_card_frame: frames.side_card_frame,
        morph: config.theme.transition_duration,
        gap_to_parent_px: config.theme.spacing.item_gap,
        submenu_connector,
        fade_extent_px: config.menus.scroll_fade_rows * menu_metrics(config).row_height_px,
        reveal_delay: config.hover_cards.pointer_delay,
    }
}

pub fn phosphor_caret<'view, Message: 'view>(
    config: &Config,
) -> impl Fn(CaretPointing, fn(&Theme) -> Color) -> Element<'view, Message> + 'view {
    let icon_size_px = config.theme.font.icon_size_px;
    move |pointing, color| {
        let caret = match pointing {
            CaretPointing::Rightward => Phosphor::CaretRight(Weight::Regular),
            CaretPointing::Leftward => Phosphor::CaretLeft(Weight::Regular),
            CaretPointing::Downward => Phosphor::CaretDown(Weight::Regular),
            CaretPointing::Nowhere => Phosphor::Empty(Weight::Regular),
        };
        IconGlyph::from(caret).view(icon_size_px, color)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct MenuAppearance {
    pub submenus: LayerAppearance,
    pub side_cards: LayerAppearance,
    pub presentation: NestedMenuPresentation,
    pub orientation: CascadeOrientation,
}

pub fn configured_nested_menu<'view, SubmenuKey, Message>(
    entries: Vec<MenuEntry<'view, SubmenuKey, Message>>,
    submenu_entries: impl FnMut(&SubmenuKey) -> Vec<MenuEntry<'view, SubmenuKey, Message>>,
    side_card: BesideRow<'view, Message>,
    menu_state: &NestedMenuState<SubmenuKey>,
    on_action: impl Fn(NestedMenuAction<SubmenuKey>) -> Message + 'view,
    config: &Config,
    appearance: MenuAppearance,
) -> Option<NestedMenuSurfaces<'view, Message>>
where
    SubmenuKey: Clone + PartialEq + 'view,
    Message: Clone + 'view,
{
    let MenuAppearance {
        submenus,
        side_cards,
        presentation,
        orientation,
    } = appearance;
    let satellite_blur = SatelliteBlur {
        submenus: submenus.backdrop_blur,
        side_cards: side_cards.backdrop_blur,
    };
    nested_menu(
        entries,
        submenu_entries,
        menu_state,
        presentation,
        on_action,
    )
    .beside_selected(side_card)
    .metrics(menu_metrics(config))
    .orientation(orientation)
    .caret(phosphor_caret(config))
    .style(menu_style(
        config,
        MenuFrames {
            submenu_frame: submenus.frame,
            side_card_frame: side_cards.frame,
        },
        presentation.submenu_connector,
    ))
    .wheel_scrolling(
        config.scrolling.wheel_line_px,
        ScrollPacing::Eased(config.scrolling.wheel_easing),
    )
    .touchpad_glide(config.scrolling.touchpad_glide)
    .publishes_regions(move |regions: &NotchedPanelRegions| {
        satellite_regions(regions, satellite_blur)
    })
    .surfaces()
}

pub fn group_cascade_menu<'view, Message: Clone + 'view>(
    groups: Vec<CascadeGroup<'view, Message>>,
    side_card: BesideRow<'view, Message>,
    menu_state: &NestedMenuState<NodeKey>,
    on_action: impl Fn(NestedMenuAction<NodeKey>) -> Message + 'view,
    config: &Config,
    appearance: MenuAppearance,
) -> Option<NestedMenuSurfaces<'view, Message>> {
    let (group_submenus, mut group_rows): (Vec<_>, HashMap<_, _>) = groups
        .into_iter()
        .map(|group| {
            (
                MenuEntry::from(MenuSubmenu::new(
                    NodeKey::Group(group.key.clone()),
                    group.group_row,
                )),
                (group.key, group.rows),
            )
        })
        .unzip();
    configured_nested_menu(
        group_submenus,
        |open_submenu| match open_submenu {
            NodeKey::Group(open_group) => group_rows
                .remove(open_group)
                .into_iter()
                .flatten()
                .map(MenuEntry::Item)
                .collect(),
            NodeKey::Menu(_) | NodeKey::Row(_) | NodeKey::Section { .. } | NodeKey::MenuItem(_) => {
                Vec::new()
            }
        },
        side_card,
        menu_state,
        on_action,
        config,
        appearance,
    )
}
