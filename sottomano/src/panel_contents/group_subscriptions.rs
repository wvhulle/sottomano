use iced::Subscription;
use sottomano_panel_nodes::group_menus::group_menu_state::MenuTopicPresence;
use sottomano_surfaces::window_list::OutputWindows;
use sottomano_system_readings::system_protocol_clients::dbus_desktop_buses::{
    SessionBus, SystemBus,
};

use crate::{panel_contents::PanelContents, shell_message::Message};

impl PanelContents {
    pub fn subscription() -> Subscription<Message> {
        OutputWindows::subscription().map(Message::OutputWindows)
    }

    pub fn session_bus_subscription(
        &self,
        session_bus: &SessionBus,
        window_menu_bar_presence: MenuTopicPresence,
    ) -> Subscription<Message> {
        Subscription::batch([
            self.window_menu_bar
                .subscription(session_bus, window_menu_bar_presence)
                .map(Message::WindowMenuBar),
            OutputWindows::launcher_entry_subscription(session_bus).map(Message::OutputWindows),
        ])
    }

    pub fn system_bus_subscription(&self, system_bus: &SystemBus) -> Subscription<Message> {
        self.panel_menus
            .system_bus_subscription(system_bus)
            .map(Message::PanelMenus)
    }
}
