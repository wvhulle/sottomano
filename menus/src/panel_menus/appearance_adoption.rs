use sottomano_surfaces::{
    background_runtime::clock::Clock, shell_theme::shell_layer_appearance::LayerAppearance,
};
use sottomano_toml_config::Config;

use super::{PanelMenus, menu_routing::PanelMenusMessage};
use crate::{
    bottom_start_zone::settings_menu::{
        appearance_presets::{AppearancePreset, ShellAppearance},
        layer_appearance_controls::AppearanceMessage,
        menu_routing::SettingsMenuMessage,
        notification_settings_group::NotificationSettingsMessage,
        panel_settings_group::PanelSettingsMessage,
        screen_edge_group::ScreenEdgeMessage,
        sidebar_settings_group::SidebarSettingsMessage,
        tooltip_settings_group::TooltipSettingsMessage,
    },
    group_indicators::node_tree::NodeAction,
    top_end_zone::{
        TopEndMessage,
        display_menu::{dark_mode_group::DarkModeMessage, menu_routing::DisplayMenuMessage},
    },
};

pub struct PresetAdoption {
    pub panel_menus_action: NodeAction<PanelMenusMessage>,
    pub menu_appearance: LayerAppearance,
}

impl PanelMenus {
    #[must_use]
    pub fn shell_appearance(&self, menu_appearance: LayerAppearance) -> ShellAppearance {
        ShellAppearance {
            scheme: self.top_end.display.dark_mode_group.scheme(),
            panels: self
                .bottom_start
                .settings
                .panel_settings_group
                .layer
                .appearance(),
            sidebar: self
                .bottom_start
                .settings
                .sidebar_settings_group
                .layer
                .appearance(),
            notifications: self
                .bottom_start
                .settings
                .notification_settings_group
                .layer
                .appearance(),
            tooltips: self
                .bottom_start
                .settings
                .tooltip_settings_group
                .layer
                .appearance(),
            menus: menu_appearance,
            panel_layout: self
                .bottom_start
                .settings
                .panel_settings_group
                .panel_layout(),
            screen_edge_shadow: self.bottom_start.settings.screen_edge_group.stored_shadow(),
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
        let scheme_message = (next.scheme != current.scheme).then_some(PanelMenusMessage::TopEnd(
            TopEndMessage::Display(DisplayMenuMessage::DarkMode(DarkModeMessage::SwitchScheme(
                next.scheme,
            ))),
        ));
        let panel_menus_action = [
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
        .map(PanelMenusMessage::from)
        .chain(scheme_message)
        .map(|message| self.update(message, config, clock))
        .collect();
        PresetAdoption {
            panel_menus_action: NodeAction::Batch(panel_menus_action),
            menu_appearance: next.menus,
        }
    }
}
