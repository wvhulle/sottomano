use std::sync::Arc;

use iced::Task;
use sottomano_compositor_model::compositor_backend::CompositorBackend;
use sottomano_panel_nodes::{app_launcher_menu, app_launcher_menu::AppLauncherMessage};
use sottomano_surfaces::background_runtime::background_work::logged_compositor_request;
use sottomano_system_readings::desktop_windows_apps::{
    app_launch_history::Launch, desktop_entries::DesktopEntries,
};

use crate::{desktop_shell::DesktopShell, shell_message::Message};

impl<Backend: CompositorBackend> DesktopShell<Backend> {
    #[tracing::instrument(level = "trace", skip_all)]
    pub(crate) fn load_launch_tracker(&mut self, launches: Vec<Launch>) -> Task<Message> {
        self.panel_contents
            .app_launcher_menu
            .adopt_launches(launches);
        self.refresh_app_launcher()
    }

    #[tracing::instrument(level = "trace", skip_all)]
    pub(crate) fn load_desktop_entries(&mut self, entries: Arc<DesktopEntries>) -> Task<Message> {
        self.panel_contents
            .app_launcher_menu
            .adopt_catalog(entries.launchable_apps());
        self.desktop_entries = entries;
        let reindexed_icons = self.icon_catalog.refresh().map(Message::IconCatalog);
        let requested_icons = self.request_icons();
        Task::batch([
            self.refresh_app_launcher(),
            reindexed_icons,
            requested_icons,
        ])
    }

    pub(crate) fn refresh_app_launcher(&mut self) -> Task<Message> {
        self.panel_contents.app_launcher_menu.rank_launches(
            &self.compositor,
            &self.window_snapshot,
            &self.desktop_entries,
            self.clock.utc(),
        );
        self.request_icons()
    }

    #[tracing::instrument(level = "trace", skip_all)]
    pub(crate) fn update_app_launcher(
        &mut self,
        launcher_message: AppLauncherMessage,
    ) -> Task<Message> {
        match self
            .panel_contents
            .app_launcher_menu
            .update(launcher_message, &self.config)
        {
            app_launcher_menu::Action::Run(task) => task.map(Message::AppLauncher),
            app_launcher_menu::Action::SendAndDismissMenu(request) => Task::batch([
                self.dismiss_menu(),
                logged_compositor_request(&self.compositor_backend, request),
            ]),
        }
    }
}
