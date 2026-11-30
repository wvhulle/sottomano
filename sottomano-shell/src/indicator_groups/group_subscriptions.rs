use iced::Subscription;
use sottomano_desktop_sources::system_protocol_clients::dbus_desktop_buses::DesktopBuses;
use sottomano_toml_config::Config;
use sottomano_widgets::{
    group_menus::group_menu_state::MenuTopicPresence,
    panel_menus::session_menu::tray_group::TrayGroup, window_list::OutputWindows,
};

use crate::{indicator_groups::ShellIndicatorGroups, shell_message::Message};

impl ShellIndicatorGroups {
    pub fn subscription(
        &self,
        config: &Config,
        buses: Option<&DesktopBuses>,
    ) -> Subscription<Message> {
        let source_demand = |family| self.group_menus.source_demand(family);
        Subscription::batch([
            TrayGroup::subscription().map(Message::Tray),
            OutputWindows::subscription(&config.output_windows.agents).map(Message::OutputWindows),
            self.panel_menus
                .subscription(buses, config, source_demand)
                .map(Message::PanelMenus),
        ])
    }

    pub fn desktop_bus_subscription(
        &self,
        config: &Config,
        buses: &DesktopBuses,
        window_menu_bar_presence: MenuTopicPresence,
    ) -> Subscription<Message> {
        let menus = &self.panel_menus;
        let source_demand = |family| self.group_menus.source_demand(family);
        Subscription::batch([
            self.window_menu_bar
                .subscription(buses, window_menu_bar_presence)
                .map(Message::WindowMenuBar),
            menus
                .bus_subscription(buses, config, source_demand)
                .map(Message::PanelMenus),
            OutputWindows::launcher_entry_subscription(buses).map(Message::OutputWindows),
        ])
    }
}
