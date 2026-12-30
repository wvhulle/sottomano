use sottomano_panel_nodes::group_indicators::node_tree::ListedMenu;
use sottomano_surfaces::menu_handles::menu_labels::MenuLabel;

use crate::{guide_tables::menu_page_stem, icon_files::site_icon_path};

fn sidebar_icon_rule(menu: &ListedMenu) -> String {
    format!(
        ".chapter a[href$=\"guide/{}.html\"]::before {{\n    content: \"\";\n    mask-image: \
         url(\"{}\");\n}}\n",
        menu_page_stem(menu),
        site_icon_path(MenuLabel::from(menu.path).glyph.into())
    )
}

pub fn sidebar_stylesheet(menus: &[ListedMenu]) -> String {
    menus
        .iter()
        .map(sidebar_icon_rule)
        .collect::<Vec<_>>()
        .join("\n")
}
