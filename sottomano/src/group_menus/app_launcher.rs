use std::sync::Arc;

use iced::Task;
use sottomano_bottom_start_zone::applications_menu::menu_routing::ApplicationsMenuMessage;
use sottomano_compositor_model::compositor_backend::CompositorBackend;
use sottomano_panel_menus::panel_menus::menu_routing::PanelMenusMessage;
use sottomano_system_readings::desktop_windows_apps::{
    app_launch_history::Launch, desktop_entries::DesktopEntries,
};

use crate::{desktop_shell::DesktopShell, shell_message::Message};

impl<Backend: CompositorBackend> DesktopShell<Backend> {
    #[tracing::instrument(level = "trace", skip_all)]
    pub(crate) fn load_launch_tracker(&mut self, launches: Vec<Launch>) -> Task<Message> {
        self.panel_contents
            .panel_menus
            .shared_state
            .app_launches
            .adopt_launches(launches);
        self.refresh_app_launcher();
        Task::none()
    }

    #[tracing::instrument(level = "trace", skip_all)]
    pub(crate) fn load_desktop_entries(&mut self, entries: Arc<DesktopEntries>) -> Task<Message> {
        let catalog = ApplicationsMenuMessage::CatalogRead(entries.launchable_apps());
        self.desktop_entries = entries;
        let catalog_adopted = self.update_panel_menus(PanelMenusMessage::from(catalog));
        self.refresh_app_launcher();
        Task::batch([
            catalog_adopted,
            self.icon_catalog.refresh().map(Message::IconCatalog),
        ])
    }

    pub(crate) fn refresh_app_launcher(&mut self) {
        self.panel_contents
            .panel_menus
            .shared_state
            .app_launches
            .rank_launches(
                &self.compositor,
                &self.window_snapshot,
                &self.desktop_entries,
                self.clock.utc(),
            );
    }
}
