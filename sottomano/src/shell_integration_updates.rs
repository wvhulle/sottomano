use std::{
    io,
    path::{Path, PathBuf},
};

use iced::Task;
use sottomano_app_integration::{
    shell_integration::shell_reports::{FinishedCommand, ShellIntegrationEvent},
    terminal::{
        WindowOpening,
        kitty::{self, KITTY_PROGRAM},
    },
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

use crate::{
    desktop_shell::DesktopShell,
    runtime_tools::{CommandPresence, command_presence},
    shell_message::Message,
};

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
        let home = &self.shell_reports.home;
        match LastFocusedTerminal::among(
            &self.compositor,
            &self.window_processes,
            &self.config.output_windows.agents,
        ) {
            LastFocusedTerminal::Kitty(kitty_pid) => self.open_window_or_start_process(
                move || kitty::open_window_in_active_directory(kitty_pid),
                PathBuf::from(KITTY_PROGRAM),
                home.clone(),
            ),
            LastFocusedTerminal::Wezterm { shell_pid } => {
                self.start_configured_terminal(&self.shell_directory_or_home(shell_pid))
            }
            LastFocusedTerminal::PtyShell {
                app,
                terminal_pid,
                shell_pid,
            } => {
                let shell_directory = self.shell_directory_or_home(shell_pid);
                let opened_directory = shell_directory.clone();
                self.open_window_or_start_process(
                    move || app.open_window(terminal_pid, &opened_directory),
                    app.installed_program(terminal_pid),
                    shell_directory,
                )
            }
            LastFocusedTerminal::NoTerminal => self.start_configured_terminal(home),
        }
    }

    fn shell_directory_or_home(&self, shell_pid: ProcessId) -> PathBuf {
        match shell_working_directory(shell_pid) {
            Ok(shell_directory) => shell_directory,
            Err(directory_failure) => {
                tracing::warn!(%shell_pid, error = %directory_failure, "shell working directory unreadable");
                self.shell_reports.home.clone()
            }
        }
    }

    fn open_window_or_start_process(
        &self,
        open_window: impl FnOnce() -> io::Result<WindowOpening> + Send + 'static,
        terminal_program: PathBuf,
        working_directory: PathBuf,
    ) -> Task<Message> {
        let compositor_backend = self.compositor_backend.clone();
        Task::future(async move { spawn_blocking(open_window).await.unwrap() }).then(
            move |window_opening| {
                match window_opening {
                    Ok(WindowOpening::JoinedRunningTerminal) => return Task::none(),
                    Ok(WindowOpening::NeedsNewProcess) => {}
                    Err(opening_failure) => {
                        tracing::warn!(error = %opening_failure, "terminal refused to open a window");
                    }
                }
                start_terminal(&compositor_backend, &terminal_program, &working_directory)
            },
        )
    }

    fn start_configured_terminal(&self, working_directory: &Path) -> Task<Message> {
        let Some(terminal_program) = self
            .config
            .launched_programs
            .terminal_command_prefix
            .first()
        else {
            return Task::none();
        };
        start_terminal(
            &self.compositor_backend,
            Path::new(terminal_program),
            working_directory,
        )
    }
}

fn start_terminal(
    compositor_backend: &impl CompositorBackend,
    terminal_program: &Path,
    working_directory: &Path,
) -> Task<Message> {
    match command_presence(terminal_program) {
        CommandPresence::Installed(installed_program) => compositor_request(
            compositor_backend,
            CompositorRequest::Spawn(vec![
                "env".to_owned(),
                "-C".to_owned(),
                working_directory.display().to_string(),
                installed_program.display().to_string(),
            ]),
        ),
        CommandPresence::Missing => {
            tracing::warn!(program = %terminal_program.display(), "terminal program not found");
            Task::done(Message::TerminalProgramMissing(
                terminal_program.to_path_buf(),
            ))
        }
    }
}
