use sottomano_bottom_start_zone::settings_menu::{
    menu_routing::SettingsMenuMessage, notification_popups_group::NotificationPopupsMessage,
    panels_group::PanelsMessage, screen_edge_group::ScreenEdgeMessage,
    sidebar_settings_group::SidebarSettingsMessage, theme_group::ThemeGroupMessage,
    tooltips_group::TooltipsMessage,
};
use sottomano_panel_nodes::{
    group_indicators::node_tree::NodeAction, layer_appearance_controls::AppearanceMessage,
};
use sottomano_shell_themes::{
    layer_appearance::LayerAppearance,
    shell_appearance::{PanelsAppearance, ShellAppearance},
    theme_store::StoredTheme,
};
use sottomano_surfaces::background_runtime::clock::Clock;
use sottomano_system_readings::desktop_windows_apps::desktop_entries::DesktopEntries;
use sottomano_toml_config::Config;

use super::{PanelMenus, menu_routing::PanelMenusMessage};

pub struct ThemeAdoption {
    pub panel_menus_action: NodeAction<PanelMenusMessage>,
    pub menu_layer_messages: Vec<AppearanceMessage>,
}

impl PanelMenus {
    #[must_use]
    pub fn theme_appearance(&self) -> ShellAppearance {
        self.bottom_start
            .settings
            .theme_group
            .selected
            .appearance(self.top_end.display.dark_mode_group.scheme())
    }

    #[must_use]
    pub fn shell_appearance(&self, menu_appearance: LayerAppearance) -> ShellAppearance {
        let settings = &self.bottom_start.settings;
        ShellAppearance {
            panels: PanelsAppearance {
                look: settings.panels_group.layer.appearance(),
                framing: settings.panels_group.framing(),
                contrast: settings.panels_group.theme_contrast,
            },
            sidebar: settings.sidebar_settings_group.layer.appearance(),
            notifications: settings.notification_popups_group.layer.appearance(),
            tooltips: settings.tooltips_group.layer.appearance(),
            menus: menu_appearance,
            screen_edge_shadow: settings.screen_edge_group.screen_edge_shadow(),
        }
    }

    pub fn adopt_theme_look(
        &mut self,
        desktop_entries: &DesktopEntries,
        config: &Config,
        clock: Clock,
    ) -> ThemeAdoption {
        let theme = self.bottom_start.settings.theme_group.selected;
        let theme_appearance = self.theme_appearance();
        let layer_look = |theme_look| AppearanceMessage::ThemeLookChanged { theme, theme_look };
        let panel_menus_action = [
            SettingsMenuMessage::Panels(PanelsMessage::Appearance(layer_look(
                theme_appearance.panels.look,
            ))),
            SettingsMenuMessage::Panels(PanelsMessage::ThemeFramingChanged {
                theme_framing: theme_appearance.panels.framing,
                theme_contrast: theme_appearance.panels.contrast,
            }),
            SettingsMenuMessage::ScreenEdge(ScreenEdgeMessage::ThemeShadowChanged {
                theme,
                theme_shadow: theme_appearance.screen_edge_shadow,
            }),
            SettingsMenuMessage::SidebarSettings(SidebarSettingsMessage::Appearance(layer_look(
                theme_appearance.sidebar,
            ))),
            SettingsMenuMessage::NotificationPopups(NotificationPopupsMessage::Appearance(
                layer_look(theme_appearance.notifications),
            )),
            SettingsMenuMessage::Tooltips(TooltipsMessage::Appearance(layer_look(
                theme_appearance.tooltips,
            ))),
        ]
        .into_iter()
        .map(PanelMenusMessage::from)
        .map(|message| self.update(message, desktop_entries, config, clock))
        .collect();
        ThemeAdoption {
            panel_menus_action: NodeAction::Batch(panel_menus_action),
            menu_layer_messages: vec![layer_look(theme_appearance.menus)],
        }
    }

    pub fn adopt_stored_theme(
        &mut self,
        stored_theme: StoredTheme,
        desktop_entries: &DesktopEntries,
        config: &Config,
        clock: Clock,
    ) -> ThemeAdoption {
        let overrides = stored_theme.overrides;
        let overrides_action = [
            SettingsMenuMessage::Theme(ThemeGroupMessage::Selected(stored_theme.theme)),
            SettingsMenuMessage::Panels(PanelsMessage::Appearance(
                AppearanceMessage::OverridesAdopted(overrides.panels),
            )),
            SettingsMenuMessage::Panels(PanelsMessage::FramingOverridesAdopted(
                overrides.panel_framing,
            )),
            SettingsMenuMessage::ScreenEdge(ScreenEdgeMessage::OverridesAdopted(
                overrides.screen_edge_shadow,
            )),
            SettingsMenuMessage::SidebarSettings(SidebarSettingsMessage::Appearance(
                AppearanceMessage::OverridesAdopted(overrides.sidebar),
            )),
            SettingsMenuMessage::NotificationPopups(NotificationPopupsMessage::Appearance(
                AppearanceMessage::OverridesAdopted(overrides.notifications),
            )),
            SettingsMenuMessage::Tooltips(TooltipsMessage::Appearance(
                AppearanceMessage::OverridesAdopted(overrides.tooltips),
            )),
        ]
        .into_iter()
        .map(PanelMenusMessage::from)
        .map(|message| self.update(message, desktop_entries, config, clock))
        .collect();
        let look_adoption = self.adopt_theme_look(desktop_entries, config, clock);
        ThemeAdoption {
            panel_menus_action: NodeAction::Batch(vec![
                NodeAction::Batch(overrides_action),
                look_adoption.panel_menus_action,
            ]),
            menu_layer_messages: [AppearanceMessage::OverridesAdopted(overrides.menus)]
                .into_iter()
                .chain(look_adoption.menu_layer_messages)
                .collect(),
        }
    }
}
