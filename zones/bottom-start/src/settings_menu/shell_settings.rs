use sottomano_panel_nodes::{
    group_indicators::node_tree::{
        ChildEvent, KeyedChildEvent, MenuFocus, NodeAction, NodeOpening,
    },
    layer_appearance_controls::LayerAppearanceControls,
};
use sottomano_shell_themes::{
    layer_appearance::ShellLayer, shell_themes::ShellTheme, theme_overrides::ShellOverrides,
};
use sottomano_surfaces::{
    indicator_keys::{
        notification_popup_indicators::NotificationPopupIndicatorKey,
        sidebar_setting_indicators::SidebarIndicatorKey,
    },
    menu_handles::menu_group_keys::SettingsGroupKey,
    node_paths::group_paths::GroupPath,
};
use sottomano_system_commands::compositor_rule_files::CompositorRulesFile;

use super::{
    launcher_settings_group::launcher_options::LauncherOptions,
    menu_appearance_group::MenuAppearanceMessage, menu_routing::SettingsMenuMessage,
    notification_popups_group::NotificationPopupsMessage,
    panels_group::panel_settings::PanelSettings,
    screen_edge_group::screen_edge_settings::ScreenEdgeSettings,
    sidebar_settings_group::SidebarSettingsMessage, theme_group::ThemeGroupMessage,
    tooltips_group::TooltipsMessage, windows_group::window_styling_controls::WindowStylingControls,
};

pub struct ShellSettings {
    pub theme: ShellTheme,
    pub panels: PanelSettings,
    pub sidebar: LayerAppearanceControls,
    pub tooltips: LayerAppearanceControls,
    pub notification_popups: LayerAppearanceControls,
    pub screen_edge: ScreenEdgeSettings,
    pub windows: WindowStylingControls,
    pub launcher: LauncherOptions,
    pub menus: LayerAppearanceControls,
}

impl From<CompositorRulesFile> for ShellSettings {
    fn from(compositor_rules: CompositorRulesFile) -> Self {
        Self {
            theme: ShellTheme::default(),
            panels: PanelSettings::default(),
            sidebar: LayerAppearanceControls::from(ShellLayer::Sidebar),
            tooltips: LayerAppearanceControls::from(ShellLayer::Tooltips),
            notification_popups: LayerAppearanceControls::from(ShellLayer::Notifications),
            screen_edge: ScreenEdgeSettings::default(),
            windows: WindowStylingControls::from(compositor_rules),
            launcher: LauncherOptions::default(),
            menus: LayerAppearanceControls::from(ShellLayer::Menus),
        }
    }
}

impl ShellSettings {
    #[must_use]
    pub const fn overrides(&self) -> ShellOverrides {
        ShellOverrides {
            panels: self.panels.layer.overrides,
            panel_framing: self.panels.framing_controls.framing_overrides,
            sidebar: self.sidebar.overrides,
            notifications: self.notification_popups.overrides,
            tooltips: self.tooltips.overrides,
            menus: self.menus.overrides,
            screen_edge_shadow: self.screen_edge.shadow_controls.overrides,
        }
    }

    pub fn close_hidden_sliders(&mut self, focus: &MenuFocus) {
        let opening = |key| focus.on_group(&GroupPath::Settings(key)).group.opening();
        if opening(SettingsGroupKey::Panels) == NodeOpening::Closed {
            self.panels.close_sliders();
        }
        if opening(SettingsGroupKey::SidebarSettings) == NodeOpening::Closed {
            self.sidebar.close();
        }
        if opening(SettingsGroupKey::Tooltips) == NodeOpening::Closed {
            self.tooltips.close();
        }
        if opening(SettingsGroupKey::NotificationPopups) == NodeOpening::Closed {
            self.notification_popups.close();
        }
        if opening(SettingsGroupKey::ScreenEdge) == NodeOpening::Closed {
            self.screen_edge.close_sliders();
        }
        if opening(SettingsGroupKey::Menus) == NodeOpening::Closed {
            self.menus.close();
        }
        if opening(SettingsGroupKey::Windows) == NodeOpening::Closed {
            self.windows.close_sliders();
        }
    }

    fn update_sidebar(
        &mut self,
        message: SidebarSettingsMessage,
    ) -> NodeAction<SidebarSettingsMessage> {
        match message {
            SidebarSettingsMessage::Appearance(message) => {
                self.sidebar.adopt(message);
                NodeAction::None
            }
            SidebarSettingsMessage::Indicator(KeyedChildEvent {
                key: SidebarIndicatorKey::Layer(layer_key),
                event: ChildEvent::Node(message),
            }) => self
                .sidebar
                .update(layer_key, message)
                .map(SidebarSettingsMessage::Indicator),
            SidebarSettingsMessage::Indicator(_) | SidebarSettingsMessage::State(_) => {
                NodeAction::None
            }
        }
    }

    fn update_tooltips(&mut self, message: TooltipsMessage) -> NodeAction<TooltipsMessage> {
        match message {
            TooltipsMessage::Appearance(message) => {
                self.tooltips.adopt(message);
                NodeAction::None
            }
            TooltipsMessage::Indicator(KeyedChildEvent {
                key,
                event: ChildEvent::Node(message),
            }) => self
                .tooltips
                .update(key, message)
                .map(TooltipsMessage::Indicator),
            TooltipsMessage::Indicator(_) | TooltipsMessage::State(_) => NodeAction::None,
        }
    }

    fn update_menus(
        &mut self,
        message: MenuAppearanceMessage,
    ) -> NodeAction<MenuAppearanceMessage> {
        match message {
            MenuAppearanceMessage::Appearance(message) => {
                self.menus.adopt(message);
                NodeAction::None
            }
            MenuAppearanceMessage::Indicator(KeyedChildEvent {
                key,
                event: ChildEvent::Node(message),
            }) => self
                .menus
                .update(key, message)
                .map(MenuAppearanceMessage::Indicator),
            MenuAppearanceMessage::Indicator(_) | MenuAppearanceMessage::State(_) => {
                NodeAction::None
            }
        }
    }

    fn update_popups(
        &mut self,
        message: NotificationPopupsMessage,
    ) -> NodeAction<NotificationPopupsMessage> {
        match message {
            NotificationPopupsMessage::Appearance(message) => {
                self.notification_popups.adopt(message);
                NodeAction::None
            }
            NotificationPopupsMessage::Indicator(KeyedChildEvent {
                key: NotificationPopupIndicatorKey::Layer(layer_key),
                event: ChildEvent::Node(message),
            }) => self
                .notification_popups
                .update(layer_key, message)
                .map(NotificationPopupsMessage::Indicator),
            NotificationPopupsMessage::Indicator(_) | NotificationPopupsMessage::State(_) => {
                NodeAction::None
            }
        }
    }

    pub fn update(&mut self, message: SettingsMenuMessage) -> NodeAction<SettingsMenuMessage> {
        match message {
            SettingsMenuMessage::Theme(ThemeGroupMessage::Selected(theme)) => {
                self.theme = theme;
                NodeAction::None
            }
            SettingsMenuMessage::Panels(message) => {
                self.panels.update(message).map(SettingsMenuMessage::Panels)
            }
            SettingsMenuMessage::SidebarSettings(message) => self
                .update_sidebar(message)
                .map(SettingsMenuMessage::SidebarSettings),
            SettingsMenuMessage::Tooltips(message) => self
                .update_tooltips(message)
                .map(SettingsMenuMessage::Tooltips),
            SettingsMenuMessage::Menus(message) => {
                self.update_menus(message).map(SettingsMenuMessage::Menus)
            }
            SettingsMenuMessage::NotificationPopups(message) => self
                .update_popups(message)
                .map(SettingsMenuMessage::NotificationPopups),
            SettingsMenuMessage::ScreenEdge(message) => self
                .screen_edge
                .update(message)
                .map(SettingsMenuMessage::ScreenEdge),
            SettingsMenuMessage::Windows(message) => self
                .windows
                .update(message)
                .map(SettingsMenuMessage::Windows),
            SettingsMenuMessage::LauncherSettings(message) => self
                .launcher
                .update(&message)
                .map(SettingsMenuMessage::LauncherSettings),
            SettingsMenuMessage::Theme(_)
            | SettingsMenuMessage::WindowListSettings(_)
            | SettingsMenuMessage::UrgencySounds(_)
            | SettingsMenuMessage::CategorySounds(_)
            | SettingsMenuMessage::MenuBehaviour(_)
            | SettingsMenuMessage::WindowMenuBarSwitch(_)
            | SettingsMenuMessage::Shared(_) => NodeAction::None,
        }
    }
}
