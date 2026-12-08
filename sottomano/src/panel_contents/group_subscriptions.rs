use iced::Subscription;
use sottomano_panel_nodes::group_menus::group_menu_state::MenuTopicPresence;
use sottomano_surfaces::window_list::OutputWindows;
use sottomano_system_readings::system_protocol_clients::dbus_desktop_buses::DesktopBuses;

use crate::{panel_contents::PanelContents, shell_message::Message};

impl PanelContents {
    pub fn subscription() -> Subscription<Message> {
        OutputWindows::subscription().map(Message::OutputWindows)
    }

    pub fn desktop_bus_subscription(
        &self,
        buses: &DesktopBuses,
        window_menu_bar_presence: MenuTopicPresence,
    ) -> Subscription<Message> {
        Subscription::batch([
            self.window_menu_bar
                .subscription(buses, window_menu_bar_presence)
                .map(Message::WindowMenuBar),
            OutputWindows::launcher_entry_subscription(buses).map(Message::OutputWindows),
            self.panel_menus
                .bus_subscription(buses)
                .map(Message::PanelMenus),
        ])
    }
}
