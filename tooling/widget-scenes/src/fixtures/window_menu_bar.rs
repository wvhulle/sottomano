use sottomano_panel_menus::panel_menus::window_menu_bar::{WindowMenuBar, WindowMenuBarMessage};
use sottomano_surfaces::icon_catalog::drawable_icon_catalog::IconCatalog;
use sottomano_system_readings::desktop_windows_apps::{
    application_menu_nodes::{
        DbusMenuItemId, MenuActivation, MenuItemIcon, MenuItemId, MenuItemSensitivity, MenuKind,
        MenuLabel, MenuNode, ToggleCheck, ToggleMark,
    },
    dbusmenu_menu_bar_layout::DbusMenuLocation,
    focused_window_menu_bar::{FocusedMenuBar, MenuActivationRoute, MenuBarMatch, ShownMenuBar},
};
use sottomano_toml_config::Config;
use zbus::{OwnedObjectPath, names::OwnedBusName};

use crate::{
    showcase_program::booting_clock,
    showcased_group::{ShowcasedGroup, ShowcasedWindowMenuBar},
};

pub const FILE_MENU_ID: MenuItemId = top_menu_id(1);
pub const FORMAT_MENU_ID: MenuItemId = top_menu_id(5);
const CHILD_POSITIONS_PER_MENU: i32 = 100;

const fn top_menu_id(position: i32) -> MenuItemId {
    MenuItemId::Dbusmenu(DbusMenuItemId::reported(position))
}

enum FixtureEntry {
    Item(&'static str),
    Unavailable(&'static str),
    Toggle(&'static str, ToggleCheck),
    Separator,
    Submenu(&'static str, Vec<FixtureEntry>),
}

fn fixture_nodes(parent: i32, entries: Vec<FixtureEntry>) -> Vec<MenuNode> {
    entries
        .into_iter()
        .zip(1..)
        .map(|(entry, position)| fixture_node(parent * CHILD_POSITIONS_PER_MENU + position, entry))
        .collect()
}

fn fixture_node(item: i32, entry: FixtureEntry) -> MenuNode {
    let item_id = DbusMenuItemId::from(item);
    let labelled = |label: &str, kind: MenuKind, children: Vec<MenuNode>| MenuNode {
        id: MenuItemId::Dbusmenu(item_id),
        activation: MenuActivation::Dbusmenu(item_id),
        label: MenuLabel::Labelled(label.to_owned()),
        sensitivity: MenuItemSensitivity::Enabled,
        kind,
        icon: MenuItemIcon::NoIcon,
        children,
    };
    match entry {
        FixtureEntry::Item(label) => labelled(label, MenuKind::Standard, Vec::new()),
        FixtureEntry::Unavailable(label) => MenuNode {
            sensitivity: MenuItemSensitivity::Disabled,
            ..labelled(label, MenuKind::Standard, Vec::new())
        },
        FixtureEntry::Toggle(label, check) => labelled(
            label,
            MenuKind::Toggle {
                mark: ToggleMark::Checkbox,
                check,
            },
            Vec::new(),
        ),
        FixtureEntry::Separator => MenuNode {
            label: MenuLabel::Unlabelled,
            ..labelled("", MenuKind::Separator, Vec::new())
        },
        FixtureEntry::Submenu(label, children) => {
            labelled(label, MenuKind::Submenu, fixture_nodes(item, children))
        }
    }
}

fn office_top_menus() -> Vec<MenuNode> {
    use FixtureEntry::{Item, Separator, Submenu, Toggle, Unavailable};
    fixture_nodes(
        0,
        vec![
            Submenu(
                "File",
                vec![
                    Item("New"),
                    Item("Open…"),
                    Submenu(
                        "Recent Documents",
                        vec![
                            Item("quarterly-report.odt"),
                            Item("budget-2027.ods"),
                            Item("meeting-notes.odt"),
                        ],
                    ),
                    Separator,
                    Item("Save"),
                    Item("Save As…"),
                    Item("Export as PDF…"),
                    Unavailable("Print…"),
                    Separator,
                    Item("Quit"),
                ],
            ),
            Submenu(
                "Edit",
                ["Undo", "Redo", "Cut", "Copy", "Paste", "Find & Replace…"]
                    .map(Item)
                    .into(),
            ),
            Submenu(
                "View",
                vec![
                    Toggle("Ruler", ToggleCheck::Checked),
                    Toggle("Status Bar", ToggleCheck::Checked),
                    Toggle("Sidebar", ToggleCheck::Unchecked),
                ],
            ),
            Submenu(
                "Insert",
                ["Image…", "Table…", "Page Break"].map(Item).into(),
            ),
            Submenu(
                "Format",
                vec![
                    Submenu(
                        "Text",
                        ["Bold", "Italic", "Underline", "Strikethrough"]
                            .map(Item)
                            .into(),
                    ),
                    Item("Paragraph…"),
                    Item("Character…"),
                ],
            ),
            Submenu(
                "Tools",
                ["Spelling…", "Word Count", "Options…"].map(Item).into(),
            ),
        ],
    )
}

fn office_menu_location() -> DbusMenuLocation {
    DbusMenuLocation {
        bus_name: OwnedBusName::try_from(":1.52").expect("static bus name"),
        menu_path: OwnedObjectPath::try_from("/MenuBar/1").expect("static object path"),
    }
}

pub fn group() -> ShowcasedGroup {
    let mut window_menu_bar = WindowMenuBar::default();
    let fixture_config = Config::default();
    let _fixture_action = window_menu_bar.update(
        WindowMenuBarMessage::MenuBarChanged(FocusedMenuBar::Shown(ShownMenuBar {
            top_menus: office_top_menus(),
            activation_route: MenuActivationRoute::DbusMenu(office_menu_location()),
            menu_bar_match: MenuBarMatch::ExactWindow,
        })),
        &fixture_config,
        booting_clock(),
    );
    ShowcasedGroup::WindowMenuBar(Box::new(ShowcasedWindowMenuBar {
        group: window_menu_bar,
        icon_catalog: IconCatalog::default(),
    }))
}
