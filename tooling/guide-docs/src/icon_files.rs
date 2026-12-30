use std::{collections::BTreeMap, iter};

use sottomano_panel_nodes::group_indicators::node_tree::{ListedGroup, ListedMenu};
use sottomano_surfaces::{
    glyph_icons::{icon_glyph::IconGlyph, phosphor::Weight},
    menu_handles::menu_labels::MenuLabel,
};

pub const ICON_DIRECTORY: &str = "icons";

pub fn site_icon_path(glyph: IconGlyph) -> String {
    format!("/guide/{ICON_DIRECTORY}/{}.svg", glyph.slug())
}

pub fn icon_tag(glyph: IconGlyph) -> String {
    format!(
        "<span class=\"shell-icon\" style=\"mask-image: url({})\"></span> ",
        site_icon_path(glyph)
    )
}

fn group_glyphs(group: &ListedGroup) -> impl Iterator<Item = IconGlyph> {
    iter::once(group.glyph).chain(group.indicators.iter().map(|indicator| indicator.glyph))
}

pub fn used_icon_files(menus: &[ListedMenu]) -> BTreeMap<String, Vec<u8>> {
    menus
        .iter()
        .flat_map(|menu| {
            iter::once(MenuLabel::from(menu.path).glyph.into())
                .chain(menu.groups.iter().flat_map(group_glyphs))
        })
        .map(|glyph| {
            (
                format!("{ICON_DIRECTORY}/{}.svg", glyph.slug()),
                glyph.with_weight(Weight::Regular).svg_data().to_vec(),
            )
        })
        .collect()
}
