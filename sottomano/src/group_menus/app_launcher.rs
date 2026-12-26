use std::sync::Arc;

use iced::Task;
use sottomano_compositor_model::compositor_backend::CompositorBackend;
use sottomano_system_readings::desktop_windows_apps::{
    app_launch_history::Launch, desktop_entries::DesktopEntries,
};

use crate::{desktop_shell::DesktopShell, shell_message::Message};

impl<Backend: CompositorBackend> DesktopShell<Backend> {
    #[tracing::instrument(level = "trace", skip_all)]
    pub(crate) fn load_launch_tracker(&mut self, launches: Vec<Launch>) -> Task<Message> {
        self.panel_contents
            .panel_menus
            .bottom_start
            .applications
            .adopt_launches(launches);
        self.refresh_app_launcher();
        Task::none()
    }

    #[tracing::instrument(level = "trace", skip_all)]
    pub(crate) fn load_desktop_entries(&mut self, entries: Arc<DesktopEntries>) -> Task<Message> {
        self.panel_contents
            .panel_menus
            .bottom_start
            .applications
            .adopt_catalog(&entries.launchable_apps());
        self.desktop_entries = entries;
        self.refresh_app_launcher();
        self.icon_catalog.refresh().map(Message::IconCatalog)
    }

    pub(crate) fn refresh_app_launcher(&mut self) {
        self.panel_contents
            .panel_menus
            .bottom_start
            .applications
            .rank_launches(
                &self.compositor,
                &self.window_snapshot,
                &self.desktop_entries,
                self.clock.utc(),
            );
    }
}
