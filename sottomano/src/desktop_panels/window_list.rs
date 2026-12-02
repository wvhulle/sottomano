use iced::Task;
use sottomano_menus::panel_menus::{
    agenda_menu::menu_routing::AgendaMenuMessage, media_menu::menu_routing::MediaMenuMessage,
    menu_routing::PanelMenusMessage,
};
use sottomano_surfaces::{
    window_list,
    window_list::{
        OutputWindowsInteraction, OutputWindowsMessage,
        window_preferences::WindowPreferenceMessage, workspace_window_rows,
    },
};

use crate::{desktop_shell::DesktopShell, shell_message::Message};

impl DesktopShell {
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
            window_list::Action::WindowList(workspace_window_rows::Action::ToggleAudio(pid)) => {
                self.panel_contents
                    .panel_menus
                    .media
                    .audio_group
                    .toggle_window_mute(pid)
                    .map(MediaMenuMessage::Audio)
                    .map(PanelMenusMessage::Media)
                    .map(Message::PanelMenus)
            }
            window_list::Action::WindowList(workspace_window_rows::Action::None) => Task::none(),
            window_list::Action::WindowList(
                workspace_window_rows::Action::WindowProcessesPaired,
            ) => {
                self.derive_window_snapshot();
                self.request_icons()
            }
            window_list::Action::WindowList(workspace_window_rows::Action::Drag(drag)) => {
                self.update_pointer_drag(drag)
            }
        };
        Task::batch([handled, self.refocus_session()])
    }

    pub(crate) fn refocus_session(&mut self) -> Task<Message> {
        self.panel_contents
            .panel_menus
            .agenda
            .session_focus_group
            .refocus(
                &self.compositor,
                self.panel_contents.output_windows.window_processes(),
            )
            .map(AgendaMenuMessage::SessionFocus)
            .map(PanelMenusMessage::Agenda)
            .map(Message::PanelMenus)
    }
}
