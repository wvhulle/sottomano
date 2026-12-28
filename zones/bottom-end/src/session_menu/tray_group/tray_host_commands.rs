use corredo::popovers::MenuEntry;
use iced::Task;
use sottomano_panel_nodes::group_menus::menu_node_entries::{
    menu_icon_side_px, menu_node_entries, menu_node_icon_requests, submenu_node_entries,
};
use sottomano_surfaces::{
    background_runtime::{
        background_work::logged_failure_task, layer_surfaces::ActivationTokenOutcome,
    },
    icon_catalog::drawable_icon_catalog::{DrawableIconSources, IconCatalog},
    indicator_keys::tray_indicators::TrayItemKey,
    menu_handles::node_key::NodeKey,
};
use sottomano_system_commands::desktop_windows_apps::status_notifier_tray_activation::{
    TrayCommand, activate_tray_item, activate_tray_item_with_token,
};
use sottomano_system_readings::{
    desktop_windows_apps::{
        application_menu_nodes::{MenuItemId, MenuNode},
        status_notifier_tray::{TrayItemIcon, TrayMenuPath},
    },
    theme_icons::icon_requests::{IconRequest, tray_item_icon_request},
};
use sottomano_toml_config::Config;

use super::{
    TrayMessage,
    tray_items::{TrayHostConnection, TrayItems},
};

impl TrayItems {
    #[must_use]
    pub fn icon_requests(&self, config: &Config) -> Vec<IconRequest> {
        let menu_icon_side_px = menu_icon_side_px(config);
        self.items
            .get()
            .into_iter()
            .flatten()
            .flat_map(|item| {
                let item_request = match &item.icon {
                    TrayItemIcon::Named {
                        icon_name,
                        item_theme_path,
                    } => Some(tray_item_icon_request(icon_name, item_theme_path)),
                    TrayItemIcon::NoIcon | TrayItemIcon::Pixmap(_) => None,
                };
                item_request
                    .into_iter()
                    .chain(menu_node_icon_requests(&item.menu, menu_icon_side_px))
            })
            .collect()
    }

    fn exported_menu_entries(
        &self,
        item_key: &TrayItemKey,
        icon_catalog: &IconCatalog,
        node_entries: impl FnOnce(
            &[MenuNode],
            DrawableIconSources<'_>,
            &dyn Fn(MenuItemId) -> TrayMessage,
        ) -> Vec<MenuEntry<'static, NodeKey, TrayMessage>>,
    ) -> Vec<MenuEntry<'static, NodeKey, TrayMessage>> {
        let Some(item) = self
            .items
            .get()
            .into_iter()
            .flatten()
            .find(|item| TrayItemKey::from(*item) == *item_key)
        else {
            return Vec::new();
        };
        let TrayMenuPath::Exported(menu_path) = item.menu_path.clone() else {
            return Vec::new();
        };
        let item_address = item.address.clone();
        let on_activate = move |id| TrayMessage::MenuItemClicked {
            address: item_address.clone(),
            menu_path: menu_path.clone(),
            id,
        };
        node_entries(
            &item.menu,
            DrawableIconSources {
                icon_catalog,
                pixmap_handles: &self.pixmap_handles,
            },
            &on_activate,
        )
    }

    #[must_use]
    pub fn item_menu_entries(
        &self,
        item_key: &TrayItemKey,
        config: &Config,
        icon_catalog: &IconCatalog,
    ) -> Vec<MenuEntry<'static, NodeKey, TrayMessage>> {
        self.exported_menu_entries(
            item_key,
            icon_catalog,
            |menu_nodes, icon_sources, on_activate| {
                menu_node_entries(menu_nodes, config, icon_sources, on_activate)
            },
        )
    }

    #[must_use]
    pub fn item_submenu_entries(
        &self,
        item_key: &TrayItemKey,
        open_submenu: &NodeKey,
        config: &Config,
        icon_catalog: &IconCatalog,
    ) -> Vec<MenuEntry<'static, NodeKey, TrayMessage>> {
        self.exported_menu_entries(
            item_key,
            icon_catalog,
            |menu_nodes, icon_sources, on_activate| {
                submenu_node_entries(menu_nodes, open_submenu, config, icon_sources, on_activate)
            },
        )
    }

    pub(in crate::session_menu) fn command(
        &self,
        command: TrayCommand,
        token: ActivationTokenOutcome,
    ) -> Task<TrayMessage> {
        let TrayHostConnection::Connected(host) = &self.host else {
            return Task::none();
        };
        let host = host.clone();
        match token {
            ActivationTokenOutcome::Issued(activation_token) => logged_failure_task(
                "tray: activate".to_owned(),
                activate_tray_item_with_token(host, command, activation_token),
            ),
            ActivationTokenOutcome::Unavailable => logged_failure_task(
                "tray: activate".to_owned(),
                activate_tray_item(host, command),
            ),
        }
    }
}
