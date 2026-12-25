use std::path::Path;

use iced::Task;
use sottomano_app_integration::{
    shell_integration::shell_reports::{FinishedCommand, ShellIntegrationEvent},
    terminal::kitty,
};
use sottomano_compositor_model::{
    compositor_backend::CompositorBackend, compositor_requests::CompositorRequest,
};
use sottomano_surfaces::background_runtime::background_work::compositor_request;
use sottomano_system_ids::ProcessId;
use sottomano_system_readings::desktop_windows_apps::{
    terminal_pairing::{
        ShellHosting,
        last_focused_terminal::{LastFocusedTerminal, shell_working_directory},
    },
    window_edge_placement::FocusedWindow,
};
use tokio::task::spawn_blocking;

use crate::{desktop_shell::DesktopShell, shell_message::Message};

const INTERRUPTED_EXIT_CODES: [i32; 2] = [130, 143];

impl<Backend: CompositorBackend> DesktopShell<Backend> {
    pub(crate) fn integrate_shell_event(&mut self, event: ShellIntegrationEvent) -> Task<Message> {
        match event {
            ShellIntegrationEvent::Reported { shell_pid, report } => {
                self.shell_reports.record(shell_pid, report);
                self.derive_window_snapshot();
                Task::none()
            }
            ShellIntegrationEvent::CommandFinished {
                shell_pid,
                report,
                finished,
            } => {
                self.shell_reports.record(shell_pid, report);
                self.derive_window_snapshot();
                self.toast_finished_command(shell_pid, &finished)
            }
            ShellIntegrationEvent::TerminalRequested => self.open_terminal_beside_focus(),
            ShellIntegrationEvent::BrowserRequested => compositor_request(
                &self.compositor_backend,
                CompositorRequest::Spawn(
                    self.config
                        .launched_programs
                        .browser_new_window_command
                        .clone(),
                ),
            ),
            ShellIntegrationEvent::FirefoxTabsReported { browser_pid, tabs } => {
                self.firefox_tabs.record(browser_pid, tabs);
                self.derive_window_snapshot();
                self.favicons
                    .track_shown_favicons(&self.window_snapshot)
                    .map(Message::FaviconsResolved)
            }
            ShellIntegrationEvent::MenuHints(request) => self.follow_menu_hint_request(request),
        }
    }

    fn toast_finished_command(
        &mut self,
        shell_pid: ProcessId,
        finished: &FinishedCommand,
    ) -> Task<Message> {
        let settings = &self.config.shell_integration;
        let Some(program) = finished.command_line.split_whitespace().next() else {
            return Task::none();
        };
        let quiet_command = settings.quiet_commands.iter().any(|quiet| quiet == program);
        let interrupted = INTERRUPTED_EXIT_CODES.contains(&finished.exit_code);
        let watched = match self.window_processes.shell_hosting(shell_pid) {
            ShellHosting::HostedIn(window) => {
                self.window_placement.focused_window == FocusedWindow::Window(window)
            }
            ShellHosting::Unhosted | ShellHosting::AmbiguouslyHosted => false,
        };
        if finished.duration < settings.command_toast_threshold
            || quiet_command
            || interrupted
            || watched
        {
            return Task::none();
        }
        let toast = self.notifications.command_finished_toast(
            shell_pid,
            program,
            finished,
            self.clock.wall,
        );
        self.admit_toast(toast)
    }

    fn open_terminal_beside_focus(&self) -> Task<Message> {
        match LastFocusedTerminal::among(
            &self.compositor,
            &self.window_processes,
            &self.config.output_windows.agents,
        ) {
            LastFocusedTerminal::Kitty(kitty_pid) => self.open_window_of_kitty(kitty_pid),
            LastFocusedTerminal::PairedShell(shell_pid) => {
                match shell_working_directory(shell_pid) {
                    Ok(shell_directory) => self.spawn_terminal_in(&shell_directory),
                    Err(directory_failure) => {
                        tracing::warn!(%shell_pid, error = %directory_failure, "shell working directory unreadable");
                        self.spawn_terminal_in(&self.shell_reports.home)
                    }
                }
            }
            LastFocusedTerminal::NoTerminal => self.spawn_terminal_in(&self.shell_reports.home),
        }
    }

    fn open_window_of_kitty(&self, kitty_pid: ProcessId) -> Task<Message> {
        let compositor_backend = self.compositor_backend.clone();
        let home_terminal_request = self.terminal_spawn_request(&self.shell_reports.home);
        Task::future(async move {
            spawn_blocking(move || kitty::open_window_in_active_directory(kitty_pid))
                .await
                .unwrap()
        })
        .then(move |kitty_launch| match kitty_launch {
            Ok(()) => Task::none(),
            Err(launch_failure) => {
                tracing::warn!(error = %launch_failure, "kitty refused to open a window");
                home_terminal_request
                    .clone()
                    .map_or_else(Task::none, |spawn_request| {
                        compositor_request(&compositor_backend, spawn_request)
                    })
            }
        })
    }

    fn spawn_terminal_in(&self, working_directory: &Path) -> Task<Message> {
        self.terminal_spawn_request(working_directory)
            .map_or_else(Task::none, |spawn_request| {
                compositor_request(&self.compositor_backend, spawn_request)
            })
    }

    fn terminal_spawn_request(&self, working_directory: &Path) -> Option<CompositorRequest> {
        let terminal_program = self
            .config
            .launched_programs
            .terminal_command_prefix
            .first()?;
        Some(CompositorRequest::Spawn(vec![
            "env".to_owned(),
            "-C".to_owned(),
            working_directory.display().to_string(),
            terminal_program.clone(),
        ]))
    }
}
