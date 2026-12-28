use iced::Subscription;
use sottomano_panel_nodes::{
    group_indicators::node_tree::{BusLink, NodeAction},
    group_menus::menu_node_entries::{PressDismissal, press_dismissal},
    menu_update::ShellRequest,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock, hover_cards::latest_source_value::LatestSourceValue,
    icon_catalog::pixmap_handles::PixmapHandles,
};
use sottomano_system_commands::desktop_windows_apps::status_notifier_tray_activation::TrayCommand;
use sottomano_system_readings::{
    desktop_windows_apps::{
        application_menu_nodes::MenuItemId,
        status_notifier_tray::{self, TrayHost, TrayItem, TrayItemsSource, TrayUpdate},
    },
    system_protocol_clients::dbus_desktop_buses::SessionBus,
};

use super::TrayMessage;

#[derive(Default)]
pub enum TrayHostConnection {
    #[default]
    Disconnected,
    Connected(TrayHost),
}

#[derive(Default)]
pub struct TrayItems {
    pub items: LatestSourceValue<TrayItemsSource>,
    pub pixmap_handles: PixmapHandles,
    pub host: TrayHostConnection,
    pub session_bus: BusLink<SessionBus>,
}

impl TrayItems {
    fn menu_item_clicked(
        &self,
        address: String,
        menu_path: String,
        id: MenuItemId,
    ) -> NodeAction<TrayMessage> {
        let dismissal = self
            .items
            .get()
            .into_iter()
            .flatten()
            .find(|item| item.address == address)
            .map_or(PressDismissal::ClosesMenu, |item| {
                press_dismissal(&item.menu, id)
            });
        let MenuItemId::Dbusmenu(item) = id else {
            return NodeAction::None;
        };
        let command = NodeAction::Shell(ShellRequest::SendTrayCommand(TrayCommand::MenuClick {
            address,
            menu_path,
            id: item,
        }));
        match dismissal {
            PressDismissal::ClosesMenu => {
                NodeAction::Batch(vec![command, NodeAction::Shell(ShellRequest::DismissMenu)])
            }
            PressDismissal::KeepsMenuOpen => command,
        }
    }

    pub fn update(&mut self, message: &TrayMessage, clock: Clock) -> NodeAction<TrayMessage> {
        match message {
            TrayMessage::Update(update) => {
                self.receive(update.clone(), clock);
                NodeAction::None
            }
            TrayMessage::Send { command, token } => {
                self.command(command.clone(), token.clone()).into()
            }
            TrayMessage::MenuItemClicked {
                address,
                menu_path,
                id,
            } => self.menu_item_clicked(address.clone(), menu_path.clone(), *id),
            TrayMessage::Indicator(_) | TrayMessage::State(_) => NodeAction::None,
        }
    }

    fn receive(&mut self, update: TrayUpdate, clock: Clock) {
        match update {
            TrayUpdate::Connected(host) => self.host = TrayHostConnection::Connected(host),
            TrayUpdate::Items(items) => {
                self.pixmap_handles = self
                    .pixmap_handles
                    .refreshed(items.iter().flat_map(TrayItem::pixmaps));
                self.items.receive(Ok(items), clock);
            }
            TrayUpdate::HostFailed(failure) => {
                self.host = TrayHostConnection::Disconnected;
                self.items.receive(Err(failure), clock);
            }
        }
    }

    pub fn subscription(&self) -> Subscription<TrayMessage> {
        self.session_bus.subscription(|session_bus| {
            Subscription::run_with(session_bus, status_notifier_tray::updates)
                .map(TrayMessage::Update)
        })
    }
}
