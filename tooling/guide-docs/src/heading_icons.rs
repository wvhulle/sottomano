use std::collections::BTreeMap;

use sottomano_panel_nodes::group_indicators::node_tree::ListedMenu;
use sottomano_surfaces::menu_handles::menu_labels::MenuLabel;

use crate::icon_files::icon_tag;

pub fn menu_heading_icons(menu: &ListedMenu) -> BTreeMap<String, String> {
    let menu_label = MenuLabel::from(menu.path);
    menu.groups
        .iter()
        .map(|group| (format!("## {}", group.title), icon_tag(group.glyph)))
        .chain([(
            format!("# {}", menu_label.title),
            icon_tag(menu_label.glyph.into()),
        )])
        .collect()
}

pub fn with_heading_icons(markdown: &str, heading_icons: &BTreeMap<String, String>) -> String {
    markdown
        .lines()
        .map(|line| match heading_icons.get(line) {
            Some(icon) => line.replacen(' ', &format!(" {icon}"), 1) + "\n",
            None => format!("{line}\n"),
        })
        .collect()
}

#[cfg(test)]
mod heading_icon_tests {
    use std::collections::BTreeMap;

    use super::with_heading_icons;

    #[test]
    fn only_known_headings_get_an_icon() {
        let heading_icons = BTreeMap::from([("## Lock".to_owned(), "<icon> ".to_owned())]);
        assert_eq!(
            with_heading_icons("## Lock\nLock\n## Permissions\n", &heading_icons),
            "## <icon> Lock\nLock\n## Permissions\n"
        );
    }
}
