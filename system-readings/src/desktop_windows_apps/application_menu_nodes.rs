use std::{fmt, sync::Arc};

use image::RgbaImage;
use serde::{Deserialize, Serialize};
use system_tray::menu::{MenuItem, MenuType, ToggleState, ToggleType, TrayMenu};
use zbus::zvariant::Type;

use crate::{
    desktop_windows_apps::{
        gtk_menus_menu_bar::{GtkMenuActivation, GtkMenuKey},
        status_notifier_tray::capped_to_side_limit,
    },
    non_empty_text::non_empty,
};

#[derive(Debug, Clone, PartialEq)]
pub enum MenuItemIcon {
    NoIcon,
    Named(String),
    Embedded(Arc<RgbaImage>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MenuLabel {
    Labelled(String),
    Unlabelled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuItemSensitivity {
    Enabled,
    Disabled,
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, Type,
)]
#[serde(transparent)]
pub struct DbusMenuItemId(i32);

impl DbusMenuItemId {
    pub const ROOT: Self = DbusMenuItemId(0);

    #[must_use]
    pub const fn reported(protocol_item: i32) -> Self {
        DbusMenuItemId(protocol_item)
    }
}

impl From<i32> for DbusMenuItemId {
    fn from(protocol_item: i32) -> Self {
        DbusMenuItemId(protocol_item)
    }
}

impl From<DbusMenuItemId> for i32 {
    fn from(item: DbusMenuItemId) -> Self {
        item.0
    }
}

impl fmt::Display for DbusMenuItemId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MenuItemId {
    Dbusmenu(DbusMenuItemId),
    GtkItem { menu: GtkMenuKey, position: usize },
    GtkSectionBreak(GtkMenuKey),
}

#[derive(Debug, Clone, PartialEq)]
pub enum MenuActivation {
    Dbusmenu(DbusMenuItemId),
    GtkAction(GtkMenuActivation),
    Inert,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MenuNode {
    pub id: MenuItemId,
    pub activation: MenuActivation,
    pub label: MenuLabel,
    pub sensitivity: MenuItemSensitivity,
    pub kind: MenuKind,
    pub icon: MenuItemIcon,
    pub children: Vec<MenuNode>,
}

impl MenuNode {
    pub fn pixmaps(&self) -> Vec<&Arc<RgbaImage>> {
        let own_pixmap = match &self.icon {
            MenuItemIcon::Embedded(pixels) => Some(pixels),
            MenuItemIcon::NoIcon | MenuItemIcon::Named(_) => None,
        };
        own_pixmap
            .into_iter()
            .chain(self.children.iter().flat_map(MenuNode::pixmaps))
            .collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToggleMark {
    Checkbox,
    Radio,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToggleCheck {
    Checked,
    Unchecked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuKind {
    Standard,
    Separator,
    Submenu,
    Toggle {
        mark: ToggleMark,
        check: ToggleCheck,
    },
}

fn menu_item_icon(menu_item: &MenuItem) -> MenuItemIcon {
    if let Some(icon_name) = menu_item
        .icon_name
        .as_deref()
        .filter(|icon_name| !icon_name.is_empty())
    {
        return MenuItemIcon::Named(icon_name.to_owned());
    }
    let Some(icon_bytes) = menu_item.icon_data.as_deref() else {
        return MenuItemIcon::NoIcon;
    };
    match image::load_from_memory(icon_bytes) {
        Ok(decoded) => MenuItemIcon::Embedded(Arc::new(capped_to_side_limit(decoded.into_rgba8()))),
        Err(decode_failure) => {
            tracing::warn!(
                label = ?menu_item.label,
                %decode_failure,
                "menu item icon: cannot decode its icon data"
            );
            MenuItemIcon::NoIcon
        }
    }
}

pub fn visible_menu_node(menu_item: &MenuItem) -> Option<MenuNode> {
    if !menu_item.visible {
        return None;
    }
    let children: Vec<MenuNode> = menu_item
        .submenu
        .iter()
        .filter_map(visible_menu_node)
        .collect();
    let kind = if menu_item.menu_type == MenuType::Separator {
        MenuKind::Separator
    } else if !children.is_empty() || menu_item.children_display.as_deref() == Some("submenu") {
        MenuKind::Submenu
    } else {
        let check = match menu_item.toggle_state {
            ToggleState::On => ToggleCheck::Checked,
            ToggleState::Off | ToggleState::Indeterminate => ToggleCheck::Unchecked,
        };
        match menu_item.toggle_type {
            ToggleType::Checkmark => MenuKind::Toggle {
                mark: ToggleMark::Checkbox,
                check,
            },
            ToggleType::Radio => MenuKind::Toggle {
                mark: ToggleMark::Radio,
                check,
            },
            ToggleType::CannotBeToggled => MenuKind::Standard,
        }
    };
    let item = DbusMenuItemId::from(menu_item.id);
    Some(MenuNode {
        id: MenuItemId::Dbusmenu(item),
        activation: MenuActivation::Dbusmenu(item),
        label: menu_item
            .label
            .as_deref()
            .map(label_without_mnemonics)
            .and_then(non_empty)
            .map_or(MenuLabel::Unlabelled, MenuLabel::Labelled),
        sensitivity: if menu_item.enabled {
            MenuItemSensitivity::Enabled
        } else {
            MenuItemSensitivity::Disabled
        },
        kind,
        icon: menu_item_icon(menu_item),
        children,
    })
}

#[must_use]
pub fn tray_menu_nodes(tray_menu: &TrayMenu) -> Vec<MenuNode> {
    tray_menu
        .submenus
        .iter()
        .filter_map(visible_menu_node)
        .collect()
}

#[must_use]
pub fn label_without_mnemonics(raw_label: &str) -> String {
    let mut cleaned_label = String::with_capacity(raw_label.len());
    let mut label_chars = raw_label.chars().peekable();
    while let Some(label_char) = label_chars.next() {
        if label_char == '_' {
            if label_chars.peek() == Some(&'_') {
                cleaned_label.push('_');
                label_chars.next();
            }
        } else {
            cleaned_label.push(label_char);
        }
    }
    cleaned_label
}
