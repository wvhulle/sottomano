use std::collections::{BTreeSet, HashMap};

use iced::Task;
use sottomano_bottom_end_zone::{
    BottomEndMessage,
    session_menu::{
        idle_pause_groups::IdlePauseMessage,
        login_session_group::{LoginSessionMessage, compositor::CompositorMessage},
        menu_routing::SessionMenuMessage,
    },
};
use sottomano_bottom_start_zone::{
    BottomStartMessage,
    settings_menu::{menu_routing::SettingsMenuMessage, windows_group::WindowsMessage},
};
use sottomano_compositor_model::{
    compositor_backend::CompositorBackend,
    compositor_ids::WorkspaceId,
    compositor_requests::CompositorRequestFailure,
    compositor_styling_model::CompositorRulesRendering,
    compositor_window_facts::WindowPid,
    compositor_window_state::{CompositorChange, CompositorUpdate},
};
use sottomano_panel_menus::{
    indicator_group_interaction::IndicatorGroupInteraction,
    panel_menus::menu_routing::PanelMenusMessage,
};
use sottomano_panel_nodes::group_menus::group_menu_state::GroupMenuTopic;
use sottomano_surfaces::workspace_switcher::{
    captured_window_images::workspace_window_capture, switcher_state::WorkspaceSwitcherMessage,
};
use sottomano_system_ids::ProcessId;
use sottomano_system_readings::{
    desktop_windows_apps::{
        configured_workspace_order::ConfiguredWorkspaces,
        focused_window_menu_bar::FocusedWindowIdentity,
        terminal_pairing::{
            PairingRefresh, WindowProcesses,
            pairing_worker_runs::{FinishedPairing, PairedProcesses, PairingRun, WindowPairing},
        },
        window_edge_placement::Placement,
        workspace_window_snapshot,
    },
    theme_icons::icon_requests::{app_icon_request, window_icon_requests},
};
use sottomano_top_center_zone::{TopCenterMessage, agenda_menu::menu_routing::AgendaMenuMessage};

use crate::{
    desktop_shell::DesktopShell,
    shell_message::{Message, ShellInteraction},
};

impl<Backend: CompositorBackend> DesktopShell<Backend> {
    pub(crate) fn derive_window_snapshot(&mut self) {
        self.window_snapshot = workspace_window_snapshot::Snapshot::derive(
            &self.compositor,
            &self.window_processes,
            &self.shell_reports,
            &self.firefox_tabs,
            &self.config.window_list.agents,
        );
    }

    #[tracing::instrument(level = "trace", skip_all)]
    pub(crate) fn adopt_window_processes(
        &mut self,
        window_processes: WindowProcesses,
    ) -> Task<Message> {
        self.window_processes = window_processes;
        self.shell_reports.forget_exited_shells();
        self.firefox_tabs.forget_exited_browsers();
        self.derive_window_snapshot();
        self.refocus_session()
    }

    #[tracing::instrument(level = "trace", skip_all)]
    pub(crate) fn show_compositor_failure(
        &mut self,
        failure: &CompositorRequestFailure,
    ) -> Task<Message> {
        tracing::warn!(error = %failure, "compositor events failed");
        self.derive_window_snapshot();
        let failure_toast = self
            .notifications
            .compositor_failure_toast(failure, self.clock.wall);
        self.admit_toast(failure_toast)
    }

    pub(crate) fn read_configured_workspace_order(&self) -> Task<Message> {
        Task::future(
            self.compositor_backend
                .configured_workspace_names(&self.config_home),
        )
        .then(|configured_order| match configured_order {
            Some(configured_names) => Task::done(Message::WorkspaceSwitcher(
                WorkspaceSwitcherMessage::ConfiguredOrderRead(
                    configured_names.map(ConfiguredWorkspaces::from_iter),
                ),
            )),
            None => Task::none(),
        })
    }

    #[tracing::instrument(level = "trace", skip_all)]
    pub(crate) fn apply_compositor_update(&mut self, update: CompositorUpdate) -> Task<Message> {
        let changed = |change| update.changes.contains(&change);
        let config_reloaded = changed(CompositorChange::ConfigReload);
        let focus_changed = changed(CompositorChange::Focus);
        let windows_changed = changed(CompositorChange::Windows);
        let workspaces_changed = changed(CompositorChange::Workspaces);
        let left_workspace = self
            .compositor
            .focused_workspace()
            .map(|workspace| workspace.id);
        let active_before: HashMap<String, WorkspaceId> = self
            .window_snapshot
            .active_workspace_ids_by_output()
            .map(|active| (active.output.to_owned(), active.workspace_id))
            .collect();
        self.compositor = update.state;
        self.window_placement = Placement::derive(&self.compositor);
        let mut tasks: Vec<Task<Message>> = vec![
            self.panel_contents
                .app_launcher_menu
                .observe_launches(&self.compositor)
                .map(Message::AppLauncher),
        ];
        if config_reloaded {
            tasks.push(self.read_configured_workspace_order());
        }
        self.derive_window_snapshot();
        self.panel_contents
            .output_windows
            .observe_active_workspaces(
                &self.window_snapshot,
                self.clock,
                self.config.window_list.workspace_slide_duration,
            );
        tasks.push(self.refocus_session());
        if focus_changed {
            tasks.push(self.collapse_groups_when_auto_collapsing());
            self.panel_contents
                .group_menus
                .close_topic_cascade(GroupMenuTopic::WindowMenuBar);
        }
        self.panel_contents.window_menu_bar.observe_focused_window(
            self.compositor.focused_window().map_or(
                FocusedWindowIdentity::NoFocusedWindow,
                FocusedWindowIdentity::from,
            ),
        );
        if windows_changed {
            tasks.push(
                self.favicons
                    .track_shown_favicons(&self.window_snapshot)
                    .map(Message::FaviconsResolved),
            );
            tasks.push(self.refresh_window_pairing());
            self.workspace_switcher
                .captured_window_images
                .forget_closed_windows(&self.compositor.windows);
            tasks.push(self.report_window_pids_to_idle_group());
        }
        if workspaces_changed
            && let Some(left_workspace) = left_workspace
            && self
                .compositor
                .focused_workspace()
                .map(|workspace| workspace.id)
                != Some(left_workspace)
        {
            tasks.push(
                workspace_window_capture(
                    &self.compositor_backend,
                    &self.window_snapshot,
                    left_workspace,
                    self.config.workspace_switcher.preview_scale,
                )
                .map(Message::WorkspaceSwitcher),
            );
        }
        if workspaces_changed {
            let switched_outputs: BTreeSet<String> = self
                .window_snapshot
                .active_workspace_ids_by_output()
                .filter(|active| active_before.get(active.output) != Some(&active.workspace_id))
                .map(|active| active.output.to_owned())
                .collect();
            tasks.push(self.hold_sidebars_after_switch(&switched_outputs));
            tasks.push(
                self.workspace_switcher
                    .observe_workspace_switch(
                        &self.window_snapshot,
                        self.config.workspace_switcher.stay_open_after_switch,
                    )
                    .map(Message::WorkspaceSwitcher),
            );
        }
        if windows_changed || workspaces_changed || focus_changed {
            self.refresh_app_launcher();
        }
        if !self.notifications.live.is_empty() {
            tasks.push(self.reflow_toasts());
        }
        Task::batch(tasks)
    }

    pub(crate) fn request_icons(&mut self) -> Task<Message> {
        let launcher_app_ids = self.panel_contents.app_launcher_menu.catalog_app_ids();
        let requests = window_icon_requests(&self.window_snapshot)
            .into_iter()
            .chain(
                self.panel_contents
                    .panel_menus
                    .bottom_end
                    .session
                    .tray_group
                    .icon_requests(&self.config),
            )
            .chain(
                self.panel_contents
                    .window_menu_bar
                    .icon_requests(&self.config),
            )
            .chain(
                launcher_app_ids
                    .iter()
                    .map(|app_id| app_icon_request(app_id)),
            )
            .chain(self.notifications.icon_requests())
            .chain(
                self.panel_contents
                    .panel_menus
                    .top_end
                    .gaming
                    .steam_games_group
                    .icon_requests(),
            );
        self.icon_catalog
            .request(requests, &self.desktop_entries)
            .map(Message::IconCatalog)
    }
}

pub(crate) fn followed_compositor_events(compositor: &impl CompositorBackend) -> Task<Message> {
    Task::run(compositor.compositor_updates(), Message::Compositor)
}

pub(crate) fn reported_compositor_version(compositor: &impl CompositorBackend) -> Task<Message> {
    Task::future(compositor.compositor_version()).then(|reported_version| match reported_version {
        Some(version) => Task::done(Message::PanelMenus(PanelMenusMessage::BottomEnd(
            BottomEndMessage::Session(SessionMenuMessage::LoginSession(
                LoginSessionMessage::Compositor(CompositorMessage::VersionReported(version)),
            )),
        ))),
        None => Task::none(),
    })
}

pub(crate) fn probed_window_tagging(compositor: &impl CompositorBackend) -> Task<Message> {
    Task::perform(compositor.window_tagging_support(), |window_tagging| {
        compositor_styling_message(WindowsMessage::WindowTaggingProbed(window_tagging))
    })
}

pub(crate) fn probed_modifier_bind_support(compositor: &impl CompositorBackend) -> Task<Message> {
    Task::perform(
        compositor.modifier_bind_support(),
        |modifier_bind_support| {
            compositor_styling_message(WindowsMessage::ModifierBindSupportProbed(
                modifier_bind_support,
            ))
        },
    )
}

fn compositor_styling_message(styling_message: WindowsMessage) -> Message {
    Message::PanelMenus(PanelMenusMessage::from(SettingsMenuMessage::Windows(
        styling_message,
    )))
}

impl<Backend: CompositorBackend> DesktopShell<Backend> {
    pub(crate) fn render_compositor_rules(
        &self,
        rendering: &CompositorRulesRendering,
    ) -> Task<Message> {
        let rendered_rules = self.compositor_backend.rendered_rules(rendering);
        Task::done(compositor_styling_message(WindowsMessage::RulesRendered(
            rendered_rules,
        )))
    }
}

pub(crate) fn switch_heat_effect(message: &Message) -> SwitchHeatEffect {
    match message {
        Message::Compositor(_)
        | Message::PanelMenus(
            PanelMenusMessage::TopCenter(TopCenterMessage::Agenda(
                AgendaMenuMessage::SessionFocus(_) | AgendaMenuMessage::Clock(_),
            ))
            | PanelMenusMessage::BottomStart(BottomStartMessage::Settings(
                SettingsMenuMessage::Windows(_) | SettingsMenuMessage::ScreenEdge(_),
            )),
        )
        | Message::Interaction(
            ShellInteraction::Group(IndicatorGroupInteraction::PanelMenus(
                PanelMenusMessage::TopCenter(TopCenterMessage::Agenda(
                    AgendaMenuMessage::SessionFocus(_) | AgendaMenuMessage::Clock(_),
                ))
                | PanelMenusMessage::BottomStart(BottomStartMessage::Settings(
                    SettingsMenuMessage::Windows(_)
                    | SettingsMenuMessage::ScreenEdge(_)
                    | SettingsMenuMessage::Theme(_),
                )),
            ))
            | ShellInteraction::PanelMenusOnSurface {
                message:
                    PanelMenusMessage::TopCenter(TopCenterMessage::Agenda(
                        AgendaMenuMessage::SessionFocus(_) | AgendaMenuMessage::Clock(_),
                    ))
                    | PanelMenusMessage::BottomStart(BottomStartMessage::Settings(
                        SettingsMenuMessage::Windows(_)
                        | SettingsMenuMessage::ScreenEdge(_)
                        | SettingsMenuMessage::Theme(_),
                    )),
                ..
            },
        ) => SwitchHeatEffect::Reheats,
        _ => SwitchHeatEffect::Unaffected,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SwitchHeatEffect {
    Reheats,
    Unaffected,
}

fn pairing_task(
    pairing_run: PairingRun<impl Future<Output = PairingRefresh> + Send + 'static>,
) -> Task<Message> {
    match pairing_run {
        PairingRun::Idle => Task::none(),
        PairingRun::Started(refreshing) => {
            Task::perform(refreshing, Message::WindowPairingRefreshed)
        }
    }
}

impl<Backend: CompositorBackend> DesktopShell<Backend> {
    pub(crate) fn refresh_window_pairing(&mut self) -> Task<Message> {
        pairing_task(self.window_pairing.refresh(&self.compositor))
    }

    pub(crate) fn finish_window_pairing(&mut self, refresh: PairingRefresh) -> Task<Message> {
        let FinishedPairing {
            paired_processes,
            next_run,
        } = self
            .window_pairing
            .finish(refresh, &self.config.window_list.agents);
        let next_refresh = pairing_task(next_run);
        match paired_processes {
            PairedProcesses::Refreshed(processes) if processes != self.window_processes => {
                Task::batch([self.adopt_window_processes(processes), next_refresh])
            }
            PairedProcesses::Refreshed(_) | PairedProcesses::Unchanged => next_refresh,
        }
    }

    fn report_window_pids_to_idle_group(&mut self) -> Task<Message> {
        let window_pids: BTreeSet<ProcessId> = self
            .compositor
            .windows
            .values()
            .filter_map(|window| match window.pid {
                WindowPid::Reported(pid) => Some(pid),
                WindowPid::Unreported => None,
            })
            .collect();
        self.update_panel_menus(PanelMenusMessage::BottomEnd(BottomEndMessage::Session(
            SessionMenuMessage::IdlePause(IdlePauseMessage::CompositorWindowPids(
                window_pids.into_iter().collect(),
            )),
        )))
    }

    pub(crate) fn restart_window_pairing(&mut self) -> Task<Message> {
        self.window_pairing = WindowPairing::from(&self.config.window_list.agents);
        self.refresh_window_pairing()
    }
}
