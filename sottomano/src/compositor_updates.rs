use iced::Task;
use sottomano_app_integration::terminal::WindowProcesses;
use sottomano_bottom_start_zone::{
    BottomStartMessage, settings_menu::menu_routing::SettingsMenuMessage,
};
use sottomano_compositor_model::{
    compositor_requests::CompositorRequestFailure,
    compositor_window_state::{CompositorChange, CompositorUpdate},
};
use sottomano_compositors::compositor_connection::{
    CompositorKind, configured_workspace_names, missing_compositor_reason,
};
use sottomano_panel_menus::{
    indicator_group_interaction::IndicatorGroupInteraction,
    panel_menus::menu_routing::PanelMenusMessage,
};
use sottomano_panel_nodes::group_menus::group_menu_state::GroupMenuTopic;
use sottomano_surfaces::workspace_switcher::switcher_state::WorkspaceSwitcherMessage;
use sottomano_system_readings::{
    desktop_windows_apps::{
        configured_workspace_order::ConfiguredWorkspaces,
        focused_window_menu_bar::FocusedWindowIdentity, window_edge_placement::Placement,
        workspace_window_snapshot,
    },
    theme_icons::icon_requests::{app_icon_request, window_icon_requests},
};
use sottomano_top_center_zone::{TopCenterMessage, agenda_menu::menu_routing::AgendaMenuMessage};

use crate::{
    desktop_shell::DesktopShell,
    shell_message::{Message, ShellInteraction},
};

impl DesktopShell {
    pub(crate) fn derive_window_snapshot(&mut self) {
        self.window_snapshot = workspace_window_snapshot::Snapshot::derive(
            &self.compositor,
            &self.window_processes,
            &self.shell_reports,
            &self.config.output_windows.agents,
        );
    }

    #[tracing::instrument(level = "trace", skip_all)]
    pub(crate) fn adopt_window_processes(
        &mut self,
        window_processes: WindowProcesses,
    ) -> Task<Message> {
        self.window_processes = window_processes;
        self.shell_reports.forget_exited_shells();
        self.derive_window_snapshot();
        Task::batch([self.request_icons(), self.refocus_session()])
    }

    #[tracing::instrument(level = "trace", skip_all)]
    pub(crate) fn show_compositor_failure(
        &mut self,
        failure: &CompositorRequestFailure,
    ) -> Task<Message> {
        tracing::warn!("{failure}");
        self.derive_window_snapshot();
        let failure_toast = self
            .notifications
            .compositor_failure_toast(failure, self.clock.wall);
        self.admit_toast(failure_toast)
    }

    pub(crate) fn read_configured_workspace_order(&self) -> Task<Message> {
        let config_home = self.config_home.clone();
        Task::future(async move { configured_workspace_names(&config_home).await }).and_then(
            |configured_names| {
                Task::done(Message::WorkspaceSwitcher(
                    WorkspaceSwitcherMessage::ConfiguredOrderRead(
                        configured_names.map(ConfiguredWorkspaces::from_iter),
                    ),
                ))
            },
        )
    }

    #[tracing::instrument(level = "trace", skip_all)]
    pub(crate) fn apply_compositor_update(&mut self, update: CompositorUpdate) -> Task<Message> {
        let changed = |change| update.changes.contains(&change);
        let config_reloaded = changed(CompositorChange::ConfigReload);
        let focus_changed = changed(CompositorChange::Focus);
        let windows_changed = changed(CompositorChange::Windows);
        let workspaces_changed = changed(CompositorChange::Workspaces);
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
                self.config.output_windows.workspace_slide_duration,
            );
        tasks.push(self.refocus_session());
        if focus_changed {
            tasks.push(self.collapse_groups_when_auto_collapsing());
            self.panel_contents
                .group_menus
                .close_topic_cascade(GroupMenuTopic::WindowMenuBar);
        }
        self.panel_contents
            .window_menu_bar
            .observe_focused_window(FocusedWindowIdentity::from(
                self.compositor.focused_window(),
            ));
        if windows_changed {
            tasks.push(
                self.favicons
                    .track_titles(&self.compositor)
                    .map(Message::FaviconsResolved),
            );
        }
        if workspaces_changed {
            tasks.push(
                self.workspace_switcher
                    .observe_workspace_switch(&self.window_snapshot)
                    .map(Message::WorkspaceSwitcher),
            );
        }
        if windows_changed || workspaces_changed || focus_changed {
            tasks.push(self.refresh_app_launcher());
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

pub(crate) fn report_missing_compositor() -> Task<Message> {
    if CompositorKind::detected().is_some() {
        return Task::none();
    }
    Task::done(Message::CompositorRequestFailed(
        CompositorRequestFailure::Unreachable {
            request: "follow windows and workspaces".to_owned(),
            reason: missing_compositor_reason(),
        },
    ))
}

pub(crate) fn switch_heat_effect(message: &Message) -> SwitchHeatEffect {
    match message {
        Message::Compositor(_)
        | Message::PanelMenus(
            PanelMenusMessage::TopCenter(TopCenterMessage::Agenda(
                AgendaMenuMessage::SessionFocus(_) | AgendaMenuMessage::Clock(_),
            ))
            | PanelMenusMessage::BottomStart(BottomStartMessage::Settings(
                SettingsMenuMessage::CompositorStyling(_) | SettingsMenuMessage::ScreenEdge(_),
            )),
        )
        | Message::Interaction(
            ShellInteraction::Group(IndicatorGroupInteraction::PanelMenus(
                PanelMenusMessage::TopCenter(TopCenterMessage::Agenda(
                    AgendaMenuMessage::SessionFocus(_) | AgendaMenuMessage::Clock(_),
                ))
                | PanelMenusMessage::BottomStart(BottomStartMessage::Settings(
                    SettingsMenuMessage::CompositorStyling(_)
                    | SettingsMenuMessage::ScreenEdge(_)
                    | SettingsMenuMessage::AppearancePresets(_),
                )),
            ))
            | ShellInteraction::PanelMenusOnSurface {
                message:
                    PanelMenusMessage::TopCenter(TopCenterMessage::Agenda(
                        AgendaMenuMessage::SessionFocus(_) | AgendaMenuMessage::Clock(_),
                    ))
                    | PanelMenusMessage::BottomStart(BottomStartMessage::Settings(
                        SettingsMenuMessage::CompositorStyling(_)
                        | SettingsMenuMessage::ScreenEdge(_)
                        | SettingsMenuMessage::AppearancePresets(_),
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
