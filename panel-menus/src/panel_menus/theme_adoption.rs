use sottomano_bottom_start_zone::settings_menu::{
    menu_appearance_group::MenuAppearanceMessage, menu_routing::SettingsMenuMessage,
    notification_popups_group::NotificationPopupsMessage, panels_group::PanelsMessage,
    screen_edge_group::ScreenEdgeMessage, sidebar_settings_group::SidebarSettingsMessage,
    theme_group::ThemeGroupMessage, tooltips_group::TooltipsMessage,
};
use sottomano_panel_nodes::{
    group_indicators::node_tree::NodeAction, layer_appearance_controls::AppearanceMessage,
};
use sottomano_shell_themes::{
    shell_appearance::{PanelsAppearance, ShellAppearance},
    theme_store::StoredTheme,
};
use sottomano_surfaces::background_runtime::clock::Clock;
use sottomano_toml_config::Config;

use super::{PanelMenus, ShellReadings, menu_routing::PanelMenusMessage};

impl PanelMenus {
    #[must_use]
    pub fn theme_appearance(&self) -> ShellAppearance {
        self.shared_state
            .shell_settings
            .theme
            .appearance(self.shared_state.dark_mode.scheme())
    }

    #[must_use]
    pub fn shell_appearance(&self) -> ShellAppearance {
        let settings = &self.shared_state.shell_settings;
        ShellAppearance {
            panels: PanelsAppearance {
                look: settings.panels.layer.appearance(),
                framing: settings.panels.framing(),
                contrast: settings.panels.theme_contrast,
            },
            sidebar: settings.sidebar.appearance(),
            notifications: settings.notification_popups.appearance(),
            tooltips: settings.tooltips.appearance(),
            menus: settings.menus.appearance(),
            screen_edge_shadow: settings.screen_edge.screen_edge_shadow(),
        }
    }

    pub fn adopt_theme_look(
        &mut self,
        shell_readings: ShellReadings<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<PanelMenusMessage> {
        let theme = self.shared_state.shell_settings.theme;
        let theme_appearance = self.theme_appearance();
        let layer_look = |theme_look| AppearanceMessage::ThemeLookChanged { theme, theme_look };
        [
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
            SettingsMenuMessage::Menus(MenuAppearanceMessage::Appearance(layer_look(
                theme_appearance.menus,
            ))),
        ]
        .into_iter()
        .map(PanelMenusMessage::from)
        .map(|message| self.update(message, shell_readings, config, clock))
        .collect()
    }

    pub fn adopt_stored_theme(
        &mut self,
        stored_theme: StoredTheme,
        shell_readings: ShellReadings<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<PanelMenusMessage> {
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
            SettingsMenuMessage::Menus(MenuAppearanceMessage::Appearance(
                AppearanceMessage::OverridesAdopted(overrides.menus),
            )),
        ]
        .into_iter()
        .map(PanelMenusMessage::from)
        .map(|message| self.update(message, shell_readings, config, clock))
        .collect();
        let look_adoption = self.adopt_theme_look(shell_readings, config, clock);
        NodeAction::Batch(vec![overrides_action, look_adoption])
    }
}
