use std::iter::once;

use corredo::{
    popovers::{MenuRow, MenuRowContent, MenuRowLayout},
    theming::text_color,
};
use iced::{Alignment, Element, widget::Row};
use sottomano_surfaces::{
    glyph_icons::icon_glyph::IconGlyph,
    indicator_group_identity::NodeName,
    shell_theme::{
        engaged_looks::glyph_looks, menu_row_metrics::menu_metrics, status_look::StatusLook,
    },
};
use sottomano_toml_config::Config;

use crate::group_indicators::node_tree::{GroupState, NodeStateMessage, PanelItem, PinState};

#[must_use]
pub fn settings_group_header<'node, Message: Clone + 'node>(
    config: &'node Config,
    layout: MenuRowLayout,
    name: &NodeName,
    glyph: IconGlyph,
    toggles: [Element<'node, Message>; 2],
) -> Element<'node, Message> {
    MenuRow::new(
        MenuRowContent::new(name.to_string())
            .icon(glyph_looks(
                glyph,
                StatusLook::default(),
                config.theme.font.icon_size_px,
            ))
            .toggles(toggles),
    )
    .view(layout, menu_metrics(config))
}

pub fn pinned_view<'node, Message: 'node>(
    pin: PinState,
    view: impl FnOnce() -> Element<'node, Message>,
) -> Vec<Element<'node, Message>> {
    match pin {
        PinState::Pinned => vec![view()],
        PinState::Unpinned => Vec::new(),
    }
}

pub fn settings_panel_strip<'node, Message: From<NodeStateMessage> + Clone + 'static>(
    config: &'node Config,
    glyph: IconGlyph,
    group_state: &GroupState,
    pinned_rows: Vec<Element<'node, Message>>,
) -> Element<'node, Message> {
    Row::with_children(
        once(
            PanelItem::new(glyph.view(config.theme.font.icon_size_px, text_color))
                .group_view(group_state, config),
        )
        .chain(pinned_rows),
    )
    .align_y(Alignment::Center)
    .into()
}
