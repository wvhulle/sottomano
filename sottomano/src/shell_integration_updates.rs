use std::path::{Path, PathBuf};

use iced::Task;
use sottomano_app_integration::terminal::{
    KITTY_APP_ID, ShellHosting, open_kitty_window,
    shell_reports::{FinishedCommand, ShellIntegrationEvent},
};
use sottomano_compositor_model::{
    compositor_backend::CompositorBackend,
    compositor_requests::CompositorRequest,
    compositor_window_facts::{WindowAppId, WindowPid},
    compositor_window_state::CompositorWindow,
};
use sottomano_ctl::system_ids::ProcessId;
use sottomano_surfaces::background_runtime::background_work::compositor_request;
use sottomano_system_readings::desktop_windows_apps::window_edge_placement::FocusedWindow;
use sottomano_toml_config::output_windows::TerminalAgentUse;
use tokio::task::spawn_blocking;

use crate::{desktop_shell::DesktopShell, shell_message::Message};

const INTERRUPTED_EXIT_CODES: [i32; 2] = [130, 143];

struct ReportedTerminal<'compositor> {
    window: &'compositor CompositorWindow,
    cwd: PathBuf,
}

impl<Backend: CompositorBackend> DesktopShell<Backend> {
    pub(crate) fn integrate_shell_event(&mut self, event: ShellIntegrationEvent) -> Task<Message> {
        match event {
            ShellIntegrationEvent::Reported { shell_pid, report } => {
                self.shell_reports.record(shell_pid, report);
                self.derive_window_snapshot();
                self.request_icons()
            }
            ShellIntegrationEvent::CommandFinished {
                shell_pid,
                report,
                finished,
            } => {
                self.shell_reports.record(shell_pid, report);
                self.derive_window_snapshot();
                Task::batch([
                    self.request_icons(),
                    self.toast_finished_command(shell_pid, &finished),
                ])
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

    fn last_focused_terminal(&self) -> Option<ReportedTerminal<'_>> {
        self.compositor
            .windows
            .values()
            .filter_map(|window| {
                let shell_pid = self.window_processes.shown_in(window.id)?;
                let reported = self.shell_reports.by_shell.get(&shell_pid)?;
                Some(ReportedTerminal {
                    window,
                    cwd: reported.cwd.clone(),
                })
            })
            .max_by_key(|terminal| terminal.window.focused_at_monotonic)
    }

    fn open_terminal_beside_focus(&self) -> Task<Message> {
        let Some(terminal) = self.last_focused_terminal() else {
            return self.spawn_terminal_in(&self.shell_reports.home);
        };
        if self.config.output_windows.agents.kitty == TerminalAgentUse::Disabled {
            return self.spawn_terminal_in(&terminal.cwd);
        }
        let WindowAppId::Reported(app_id) = &terminal.window.app_id else {
            return self.spawn_terminal_in(&terminal.cwd);
        };
        let WindowPid::Reported(kitty_pid) = terminal.window.pid else {
            return self.spawn_terminal_in(&terminal.cwd);
        };
        if app_id != KITTY_APP_ID {
            return self.spawn_terminal_in(&terminal.cwd);
        }
        let cwd = terminal.cwd;
        Task::future(async move {
            spawn_blocking(move || open_kitty_window(kitty_pid, &cwd))
                .await
                .unwrap()
                .inspect_err(|launch_failure| {
                    tracing::warn!(error = %launch_failure, "kitty refused to open a window");
                })
        })
        .discard()
    }

    fn spawn_terminal_in(&self, cwd: &Path) -> Task<Message> {
        let Some(terminal_program) = self
            .config
            .launched_programs
            .terminal_command_prefix
            .first()
        else {
            return Task::none();
        };
        compositor_request(
            &self.compositor_backend,
            CompositorRequest::Spawn(vec![
                "env".to_owned(),
                "-C".to_owned(),
                cwd.display().to_string(),
                terminal_program.clone(),
            ]),
        )
    }
}
