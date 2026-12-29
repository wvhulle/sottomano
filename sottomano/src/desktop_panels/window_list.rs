use iced::Task;
use sottomano_compositor_model::compositor_backend::CompositorBackend;
use sottomano_panel_menus::panel_menus::menu_routing::PanelMenusMessage;
use sottomano_panel_nodes::group_indicators::node_tree::BusLink;
use sottomano_surfaces::{
    background_runtime::background_work::logged_failure_task,
    window_list,
    window_list::{
        OutputWindowsInteraction, OutputWindowsMessage,
        window_preferences::WindowPreferenceMessage,
        workspace_window_rows::{self, AudioToggleTarget, TabCommandTarget},
    },
};
use sottomano_system_readings::desktop_notifications::{
    publish_browser_windows, request_browser_tab_command,
};
use sottomano_top_center_zone::agenda_menu::menu_routing::AgendaMenuMessage;

use crate::{desktop_shell::DesktopShell, shell_message::Message};

impl<Backend: CompositorBackend> DesktopShell<Backend> {
    #[tracing::instrument(level = "trace", skip_all)]
    pub(crate) fn update_output_windows(
        &mut self,
        window_message: OutputWindowsMessage,
    ) -> Task<Message> {
        let action = self
            .panel_contents
            .output_windows
            .update(window_message, self.clock);
        self.run_output_windows_action(action)
    }

    #[tracing::instrument(level = "trace", skip_all)]
    pub(crate) fn update_window_preference(
        &mut self,
        preference: WindowPreferenceMessage,
    ) -> Task<Message> {
        self.panel_contents
            .output_windows
            .update_preference(preference)
            .map(Message::WindowPreference)
    }

    pub(crate) fn interact_output_windows(
        &mut self,
        window_interaction: OutputWindowsInteraction,
    ) -> Task<Message> {
        let action = self
            .panel_contents
            .output_windows
            .interact(window_interaction);
        self.run_output_windows_action(action)
    }

    fn run_output_windows_action(&mut self, action: window_list::Action) -> Task<Message> {
        let handled = match action {
            window_list::Action::WindowList(
                workspace_window_rows::Action::ToggleAudio(AudioToggleTarget::BrowserTab(target))
                | workspace_window_rows::Action::CommandTab(target),
            ) => self.request_browser_tab_command(target),
            window_list::Action::WindowList(workspace_window_rows::Action::ToggleAudio(
                AudioToggleTarget::WindowProcess(pid),
            )) => {
                self.panel_contents
                    .panel_menus
                    .shared_state
                    .audio_session
                    .toggle_window_mute(pid);
                Task::none()
            }
            window_list::Action::WindowList(workspace_window_rows::Action::None) => Task::none(),
            window_list::Action::WindowList(workspace_window_rows::Action::Drag(drag)) => {
                self.update_pointer_drag(drag)
            }
        };
        Task::batch([handled, self.refocus_session()])
    }

    fn request_browser_tab_command(&self, target: TabCommandTarget) -> Task<Message> {
        let BusLink::Connected(session_bus) = &self.session_bus else {
            return Task::none();
        };
        logged_failure_task(
            "browser tab command".to_owned(),
            request_browser_tab_command(
                session_bus.connection.clone(),
                target.browser_pid,
                target.tab_id,
                target.command,
            ),
        )
    }

    pub(crate) fn publish_new_tab_placement(&self) -> Task<Message> {
        let BusLink::Connected(session_bus) = &self.session_bus else {
            return Task::none();
        };
        logged_failure_task(
            "new tab placement".to_owned(),
            publish_browser_windows(
                session_bus.connection.clone(),
                self.config.browser_windows.clone(),
            ),
        )
    }

    pub(crate) fn refocus_session(&mut self) -> Task<Message> {
        self.panel_contents
            .panel_menus
            .shared_state
            .session_focus
            .refocus(&self.compositor, &self.window_processes, &self.firefox_tabs)
            .map(AgendaMenuMessage::SessionFocus)
            .map(PanelMenusMessage::from)
            .map(Message::PanelMenus)
    }
}
