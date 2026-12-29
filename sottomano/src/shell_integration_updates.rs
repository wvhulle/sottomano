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
use sottomano_bus_contract::browser_page_reports::{
    BrowserTabId, HostFrame, NewWindowContext, NewWindowPage,
};
use sottomano_compositor_model::{
    compositor_backend::CompositorBackend,
    compositor_requests::CompositorRequest,
    program_launches::{LaunchDirectory, ProgramLaunch},
};
use sottomano_panel_nodes::group_indicators::node_tree::BusLink;
use sottomano_surfaces::background_runtime::background_work::{
    compositor_request, logged_failure_task,
};
use sottomano_system_ids::ProcessId;
use sottomano_system_readings::{
    desktop_notifications::request_browser_host_frame,
    desktop_windows_apps::{
        last_focused_firefox::LastFocusedFirefox,
        terminal_pairing::{
            ShellHosting,
            last_focused_terminal::{LastFocusedTerminal, shell_working_directory},
        },
        window_edge_placement::FocusedWindow,
    },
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
            ShellIntegrationEvent::BrowserRequested(page) => self.open_browser_window(page),
            ShellIntegrationEvent::BrowserReopenRequested => self.reopen_browser_window(),
            ShellIntegrationEvent::FirefoxTabsReported {
                browser_pid,
                reporter_bus_name,
                tabs,
            } => {
                self.firefox_tabs
                    .record(browser_pid, reporter_bus_name, tabs);
                self.derive_window_snapshot();
                Task::batch([
                    self.favicons
                        .track_shown_favicons(&self.window_snapshot)
                        .map(Message::FaviconsResolved),
                    self.refocus_session(),
                ])
            }
            ShellIntegrationEvent::MenuHints(request) => self.follow_menu_hint_request(request),
        }
    }

    pub(crate) fn ask_last_focused_firefox(
        &mut self,
        frame_beside: impl FnOnce(BrowserTabId) -> HostFrame,
        without_firefox: impl FnOnce(&Self) -> Task<Message>,
    ) -> Task<Message> {
        self.firefox_tabs.forget_exited_browsers();
        let LastFocusedFirefox::Reporting {
            browser_pid,
            tab_id,
        } = LastFocusedFirefox::among(&self.compositor, &self.firefox_tabs)
        else {
            return without_firefox(self);
        };
        let BusLink::Connected(session_bus) = &self.session_bus else {
            return without_firefox(self);
        };
        logged_failure_task(
            "browser request".to_owned(),
            request_browser_host_frame(
                session_bus.connection.clone(),
                browser_pid,
                frame_beside(tab_id),
            ),
        )
    }

    fn open_browser_window(&mut self, page: NewWindowPage) -> Task<Message> {
        let spawned_page = page.clone();
        self.ask_last_focused_firefox(
            |tab_id| HostFrame::OpenWindow {
                context: NewWindowContext::LikeTab { tab_id },
                page,
            },
            |shell| shell.start_configured_browser(spawned_page),
        )
    }

    fn reopen_browser_window(&mut self) -> Task<Message> {
        self.ask_last_focused_firefox(
            |_| HostFrame::ReopenWindow,
            |_| {
                tracing::warn!("no reporting browser to reopen a window in");
                Task::none()
            },
        )
    }

    fn start_configured_browser(&self, page: NewWindowPage) -> Task<Message> {
        let mut browser_command = self
            .config
            .launched_programs
            .browser_new_window_command
            .clone();
        match page {
            NewWindowPage::Blank => {}
            NewWindowPage::Address { url } => browser_command.push(url),
        }
        match ProgramLaunch::try_from(browser_command) {
            Ok(launch) => {
                compositor_request(&self.compositor_backend, CompositorRequest::Spawn(launch))
            }
            Err(launch_failure) => {
                tracing::warn!(error = %launch_failure, "no browser configured");
                Task::none()
            }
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
            &self.config.window_list.agents,
        ) {
            LastFocusedTerminal::Kitty(kitty_pid) => self.open_window_or_start_process(
                move || kitty::open_window_in_active_directory(kitty_pid),
                terminal_launch(KITTY_PROGRAM, home.clone()),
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
                    terminal_launch(app.installed_program(terminal_pid), shell_directory),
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
        process_launch: ProgramLaunch,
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
                compositor_request(
                    &compositor_backend,
                    CompositorRequest::Spawn(process_launch.clone()),
                )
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
        compositor_request(
            &self.compositor_backend,
            CompositorRequest::Spawn(terminal_launch(
                terminal_program,
                working_directory.to_path_buf(),
            )),
        )
    }
}

fn terminal_launch(
    terminal_program: impl Into<PathBuf>,
    working_directory: PathBuf,
) -> ProgramLaunch {
    ProgramLaunch {
        working_directory: LaunchDirectory::At(working_directory),
        ..ProgramLaunch::new(terminal_program, [])
    }
}
