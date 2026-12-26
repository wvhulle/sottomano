use corredo::{
    engagement::Engagement,
    popovers::{
        IconColumn, MenuEntry, MenuItem, MenuRow, MenuRowContent, MenuRowEmphasis, MenuRowLayout,
        MenuSubmenu,
    },
    value_controls::{SwitchResponse, TogglePosition, radio_mark, toggle_switch},
};
use iced::{Element, mouse::Interaction};
use sottomano_surfaces::{
    icon_catalog::{
        crisp_icon_size::crisp_icon_side_px,
        drawable_icon_catalog::{DrawableIcon, DrawableIconSources, ShownIcon},
    },
    menu_handles::node_key::NodeKey,
    shell_theme::{engaged_looks::shown_icon_looks, menu_row_metrics::menu_metrics},
};
use sottomano_system_readings::{
    desktop_windows_apps::application_menu_nodes::{
        MenuItemIcon, MenuItemId, MenuItemSensitivity, MenuKind, MenuLabel, MenuNode, ToggleCheck,
        ToggleMark,
    },
    theme_icons::icon_requests::{IconRequest, menu_row_icon_request},
};
use sottomano_toml_config::Config;

fn menu_row_icon<Message: 'static>(
    icon_sources: DrawableIconSources<'_>,
    menu_item_icon: &MenuItemIcon,
    config: &Config,
) -> Option<impl Fn(Engagement) -> Element<'static, Message> + 'static> {
    let shown_icon = match menu_item_icon {
        MenuItemIcon::NoIcon => return None,
        MenuItemIcon::Named(icon_name) => icon_sources
            .icon_catalog
            .drawable_icon(&menu_row_icon_request(icon_name, menu_icon_side_px(config)))
            .shown(config),
        MenuItemIcon::Embedded(pixels) => ShownIcon::Drawable(DrawableIcon {
            handle: icon_sources.pixmap_handles.pixmap_handle(pixels),
            design_side_px: pixels.width().max(pixels.height()) as f32,
        }),
    };
    let icon_size_px = config.theme.font.icon_size_px;
    let shown_side_px = match &shown_icon {
        ShownIcon::Drawable(drawable_icon) => {
            crisp_icon_side_px(drawable_icon.design_side_px, icon_size_px)
        }
        ShownIcon::Pending { .. } | ShownIcon::Missing => icon_size_px,
    };
    Some(shown_icon_looks(shown_icon, shown_side_px))
}

#[must_use]
pub fn menu_icon_side_px(config: &Config) -> u16 {
    config.theme.font.icon_size_px.round() as u16
}

#[must_use]
pub fn menu_node_icon_requests(nodes: &[MenuNode], menu_icon_side_px: u16) -> Vec<IconRequest> {
    nodes
        .iter()
        .flat_map(|node| {
            let own_request = match &node.icon {
                MenuItemIcon::Named(icon_name) => {
                    Some(menu_row_icon_request(icon_name, menu_icon_side_px))
                }
                MenuItemIcon::NoIcon | MenuItemIcon::Embedded(_) => None,
            };
            own_request
                .into_iter()
                .chain(menu_node_icon_requests(&node.children, menu_icon_side_px))
        })
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PressDismissal {
    ClosesMenu,
    KeepsMenuOpen,
}

#[must_use]
pub fn press_dismissal(nodes: &[MenuNode], item_id: MenuItemId) -> PressDismissal {
    match pressed_node(nodes, item_id).map(|node| node.kind) {
        Some(MenuKind::Toggle { .. }) => PressDismissal::KeepsMenuOpen,
        Some(MenuKind::Standard | MenuKind::Submenu | MenuKind::Separator) | None => {
            PressDismissal::ClosesMenu
        }
    }
}

#[must_use]
pub fn pressed_node(nodes: &[MenuNode], item_id: MenuItemId) -> Option<&MenuNode> {
    nodes.iter().find_map(|node| {
        if node.id == item_id {
            Some(node)
        } else {
            pressed_node(&node.children, item_id)
        }
    })
}

pub fn menu_node_entries<Message: Clone + 'static>(
    nodes: &[MenuNode],
    config: &Config,
    icon_sources: DrawableIconSources<'_>,
    on_activate: &dyn Fn(MenuItemId) -> Message,
) -> Vec<MenuEntry<'static, NodeKey, Message>> {
    let contents: Vec<_> = nodes
        .iter()
        .map(|node| node_row_content(node, config, icon_sources))
        .collect();
    let row_layout = MenuRowLayout::in_panel(IconColumn::shared_by(
        contents.iter().map(MenuRowContent::icon_column),
    ));
    let metrics = menu_metrics(config);
    nodes
        .iter()
        .zip(contents)
        .map(|(node, content)| match node.kind {
            MenuKind::Separator => MenuEntry::Divider,
            MenuKind::Submenu => {
                let header = MenuRow::new(content).view(row_layout, metrics);
                if node.children.is_empty() {
                    MenuSubmenu::empty(NodeKey::MenuItem(node.id), header).into()
                } else {
                    MenuSubmenu::new(NodeKey::MenuItem(node.id), header).into()
                }
            }
            MenuKind::Standard | MenuKind::Toggle { .. } => match node.sensitivity {
                MenuItemSensitivity::Enabled => MenuItem::new(
                    MenuRow::new(content)
                        .on_press(on_activate(node.id))
                        .view(row_layout, metrics),
                    MenuRowEmphasis::Plain,
                )
                .into(),
                MenuItemSensitivity::Disabled => MenuItem::new(
                    MenuRow::new(content)
                        .cursor(Interaction::NotAllowed)
                        .view(row_layout, metrics),
                    MenuRowEmphasis::Unavailable,
                )
                .into(),
            },
        })
        .collect()
}

pub fn submenu_node_entries<Message: Clone + 'static>(
    nodes: &[MenuNode],
    open_submenu: &NodeKey,
    config: &Config,
    icon_sources: DrawableIconSources<'_>,
    on_activate: &dyn Fn(MenuItemId) -> Message,
) -> Vec<MenuEntry<'static, NodeKey, Message>> {
    let NodeKey::MenuItem(submenu_item) = open_submenu else {
        return Vec::new();
    };
    let Some(submenu_node) = pressed_node(nodes, *submenu_item) else {
        return Vec::new();
    };
    menu_node_entries(&submenu_node.children, config, icon_sources, on_activate)
}

fn node_row_content<Message: 'static>(
    node: &MenuNode,
    config: &Config,
    icon_sources: DrawableIconSources<'_>,
) -> MenuRowContent<'static, Message> {
    let icon_size = config.theme.font.icon_size_px;
    let content = MenuRowContent::new(match &node.label {
        MenuLabel::Labelled(label) => label.clone(),
        MenuLabel::Unlabelled => String::new(),
    });
    let content = match menu_row_icon(icon_sources, &node.icon, config) {
        Some(row_icon) => content.icon(row_icon),
        None => content,
    };
    let MenuKind::Toggle { mark, check } = node.kind else {
        return content;
    };
    let toggle_position = match check {
        ToggleCheck::Checked => TogglePosition::On,
        ToggleCheck::Unchecked => TogglePosition::Off,
    };
    let response = match node.sensitivity {
        MenuItemSensitivity::Enabled => SwitchResponse::Pressable,
        MenuItemSensitivity::Disabled => SwitchResponse::Inert,
    };
    match mark {
        ToggleMark::Checkbox => content.value(
            toggle_switch(
                toggle_position,
                config.theme.line_widths.outlines_and_dividers,
            )
            .size(icon_size)
            .response(response),
        ),
        ToggleMark::Radio => content.value(
            radio_mark(
                toggle_position,
                config.theme.line_widths.outlines_and_dividers,
            )
            .size(icon_size)
            .response(response),
        ),
    }
}
