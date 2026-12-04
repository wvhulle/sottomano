use sottomano_surfaces::{
    background_runtime::clock::Clock, shell_theme::shell_layer_appearance::LayerAppearance,
};
use sottomano_toml_config::Config;

use super::{
    PanelMenus,
    display_menu::{dark_mode_group::DarkModeInteraction, menu_routing::DisplayMenuInteraction},
    menu_routing::{PanelMenusInteraction, PanelMenusMessage},
    menu_update::MenuUpdate,
    settings_menu::{
        appearance_presets::{AppearancePreset, ShellAppearance},
        layer_appearance_controls::AppearanceMessage,
        menu_routing::SettingsMenuMessage,
        notification_settings_group::NotificationSettingsMessage,
        panel_settings_group::PanelSettingsMessage,
        screen_edge_group::ScreenEdgeMessage,
        sidebar_settings_group::SidebarSettingsMessage,
        tooltip_settings_group::TooltipSettingsMessage,
    },
};

pub struct PresetAdoption {
    pub panel_menus_update: MenuUpdate<PanelMenusMessage>,
    pub menu_appearance: LayerAppearance,
}

impl PanelMenus {
    #[must_use]
    pub fn shell_appearance(&self, menu_appearance: LayerAppearance) -> ShellAppearance {
        ShellAppearance {
            scheme: self.display.dark_mode_group.scheme(),
            panels: self.settings.panel_settings_group.layer.appearance(),
            sidebar: self.settings.sidebar_settings_group.layer.appearance(),
            notifications: self.settings.notification_settings_group.layer.appearance(),
            tooltips: self.settings.tooltip_settings_group.layer.appearance(),
            menus: menu_appearance,
            panel_layout: self.settings.panel_settings_group.panel_layout(),
            screen_edge_shadow: self.settings.screen_edge_group.stored_shadow(),
        }
    }

    pub fn adopt_appearance_preset(
        &mut self,
        preset: AppearancePreset,
        menu_appearance: LayerAppearance,
        config: &Config,
        clock: Clock,
    ) -> PresetAdoption {
        let current = self.shell_appearance(menu_appearance);
        let next = preset.applied_to(current);
        let settings_updates: Vec<MenuUpdate<PanelMenusMessage>> = [
            SettingsMenuMessage::PanelSettings(PanelSettingsMessage::Appearance(
                AppearanceMessage::Adopted(next.panels),
            )),
            SettingsMenuMessage::PanelSettings(PanelSettingsMessage::LayoutAdopted(
                next.panel_layout,
            )),
            SettingsMenuMessage::ScreenEdge(ScreenEdgeMessage::Adopted(next.screen_edge_shadow)),
            SettingsMenuMessage::SidebarSettings(SidebarSettingsMessage::Appearance(
                AppearanceMessage::Adopted(next.sidebar),
            )),
            SettingsMenuMessage::NotificationSettings(NotificationSettingsMessage::Appearance(
                AppearanceMessage::Adopted(next.notifications),
            )),
            SettingsMenuMessage::TooltipSettings(TooltipSettingsMessage::Appearance(
                AppearanceMessage::Adopted(next.tooltips),
            )),
        ]
        .into_iter()
        .map(|settings_message| {
            self.update(PanelMenusMessage::Settings(settings_message), config, clock)
        })
        .collect();
        let scheme_update = (next.scheme != current.scheme).then(|| {
            self.interact(
                PanelMenusInteraction::Display(DisplayMenuInteraction::DarkMode(
                    DarkModeInteraction::SwitchScheme(next.scheme),
                )),
                config,
                clock,
            )
        });
        PresetAdoption {
            panel_menus_update: settings_updates.into_iter().chain(scheme_update).collect(),
            menu_appearance: next.menus,
        }
    }
}
