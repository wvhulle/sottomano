use iced::Task;
use sottomano_bottom_end_zone::{
    BottomEndMessage,
    session_menu::{
        idle_pause_groups::IdlePauseMessage, menu_routing::SessionMenuMessage,
        tray_group::TrayMessage,
    },
};
use sottomano_compositor_model::{
    compositor_backend::CompositorBackend, compositor_requests::CompositorRequest,
    program_launches::ProgramLaunch,
};
use sottomano_panel_menus::panel_menus::{
    ShellReadings, menu_routing::PanelMenusMessage, theme_adoption::ThemeAdoption,
};
use sottomano_panel_nodes::{
    group_indicators::{app_window_focus::AppWindowFocus, node_tree::NodeAction},
    group_menus::{
        group_menu_state::GroupMenuMessage, menu_appearance_group::MenuAppearanceMessage,
    },
    menu_update::ShellRequest,
};
use sottomano_shell_themes::{
    shell_themes::ShellTheme,
    theme_overrides::ShellOverrides,
    theme_store::{self, StoredTheme},
};
use sottomano_surfaces::{
    background_runtime::{
        background_work::{compositor_request, logged_compositor_request, logged_failure_task},
        layer_surfaces::{ActivationTokenOutcome, activation_token_request},
    },
    menu_handles::group_menu_topic::GroupMenuTopic,
    node_paths::group_paths::GroupPath,
};
use sottomano_system_commands::desktop_windows_apps::status_notifier_tray_activation::TrayCommand;

use crate::{desktop_shell::DesktopShell, shell_message::Message};

impl<Backend: CompositorBackend> DesktopShell<Backend> {
    #[tracing::instrument(level = "trace", skip_all)]
    pub(crate) fn update_panel_menus(&mut self, message: PanelMenusMessage) -> Task<Message> {
        let action = self.panel_contents.panel_menus.update(
            message,
            ShellReadings {
                desktop_entries: &self.desktop_entries,
                icon_catalog: &self.icon_catalog,
                outputs: &self.outputs,
                window_placement: &self.window_placement,
                notification_status: self.notification_status(),
                menu_overrides: self
                    .panel_contents
                    .group_menus
                    .appearance_group
                    .layer
                    .overrides,
                workspace_switcher: &self.workspace_switcher,
                window_list: &self.panel_contents.output_windows.window_list,
                toast_arrangement: self.notifications.settings.toast_arrangement,
                menu_output: self.hover_card.menu_output(),
            },
            &self.config,
            self.clock,
        );
        self.apply_node_action(action)
    }

    fn apply_theme_adoption(&mut self, adoption: ThemeAdoption) -> Task<Message> {
        let ThemeAdoption {
            panel_menus_action,
            menu_layer_messages,
        } = adoption;
        let panel_menus_adopted = self.apply_node_action(panel_menus_action);
        let menus_adopted: Vec<_> = menu_layer_messages
            .into_iter()
            .map(|layer_message| {
                self.update_group_menus(GroupMenuMessage::MenuAppearance(
                    MenuAppearanceMessage::Appearance(layer_message),
                ))
            })
            .collect();
        Task::batch([panel_menus_adopted, Task::batch(menus_adopted)])
    }

    pub(crate) fn adopt_stored_theme(&mut self, stored_theme: StoredTheme) -> Task<Message> {
        let adoption = self.panel_contents.panel_menus.adopt_stored_theme(
            stored_theme,
            ShellReadings {
                desktop_entries: &self.desktop_entries,
                icon_catalog: &self.icon_catalog,
                outputs: &self.outputs,
                window_placement: &self.window_placement,
                notification_status: self.notification_status(),
                menu_overrides: self
                    .panel_contents
                    .group_menus
                    .appearance_group
                    .layer
                    .overrides,
                workspace_switcher: &self.workspace_switcher,
                window_list: &self.panel_contents.output_windows.window_list,
                toast_arrangement: self.notifications.settings.toast_arrangement,
                menu_output: self.hover_card.menu_output(),
            },
            &self.config,
            self.clock,
        );
        self.apply_theme_adoption(adoption)
    }

    pub(crate) fn adopt_theme_look(&mut self) -> Task<Message> {
        let adoption = self.panel_contents.panel_menus.adopt_theme_look(
            ShellReadings {
                desktop_entries: &self.desktop_entries,
                icon_catalog: &self.icon_catalog,
                outputs: &self.outputs,
                window_placement: &self.window_placement,
                notification_status: self.notification_status(),
                menu_overrides: self
                    .panel_contents
                    .group_menus
                    .appearance_group
                    .layer
                    .overrides,
                workspace_switcher: &self.workspace_switcher,
                window_list: &self.panel_contents.output_windows.window_list,
                toast_arrangement: self.notifications.settings.toast_arrangement,
                menu_output: self.hover_card.menu_output(),
            },
            &self.config,
            self.clock,
        );
        self.apply_theme_adoption(adoption)
    }

    fn choose_shell_theme(&mut self, theme: ShellTheme) -> Task<Message> {
        Task::batch([
            self.adopt_stored_theme(StoredTheme {
                theme,
                overrides: ShellOverrides::default(),
            }),
            logged_failure_task(
                "shell theme: select".to_owned(),
                theme_store::select_theme(theme),
            ),
        ])
    }

    pub(crate) fn apply_node_action(
        &mut self,
        action: NodeAction<PanelMenusMessage>,
    ) -> Task<Message> {
        match action {
            NodeAction::None => Task::none(),
            NodeAction::Run(task) => task.map(Message::PanelMenus),
            NodeAction::Alerts(alerts) => {
                self.panel_alerts.record(alerts);
                Task::none()
            }
            NodeAction::Raised(_) => {
                unreachable!("a group addresses the alerts its indicators raise")
            }
            NodeAction::Notify(notice) => Task::done(Message::ShellNotices(vec![notice])),
            NodeAction::NotifyWithActions(actionable) => self.show_actionable_notice(actionable),
            NodeAction::Shell(request) => self.run_shell_request(request),
            NodeAction::Batch(actions) => Task::batch(
                actions
                    .into_iter()
                    .map(|action| self.apply_node_action(action))
                    .collect::<Vec<_>>(),
            ),
        }
    }

    fn run_shell_request(&mut self, request: ShellRequest<PanelMenusMessage>) -> Task<Message> {
        match request {
            ShellRequest::FocusAppWindow(focus) => {
                self.focus_app_window(focus, Message::PanelMenus)
            }
            ShellRequest::Compositor(request) => {
                compositor_request(&self.compositor_backend, request)
            }
            ShellRequest::CompositorLogged(request) => {
                logged_compositor_request(&self.compositor_backend, request)
            }
            ShellRequest::SystemServiceAction(service_action) => {
                self.perform_system_service_action(service_action)
            }
            ShellRequest::ReconnectBus(bus) => self.reconnect_bus(bus),
            ShellRequest::RenderCompositorRules(rendering) => {
                self.render_compositor_rules(&rendering)
            }
            ShellRequest::ReservePanelSpace => self.reserve(),
            ShellRequest::DismissMenu => self.dismiss_menu(),
            ShellRequest::SendTrayCommand(command) => {
                self.send_tray_command_with_activation_token(command)
            }
            ShellRequest::Notification(notification) => self.update_notification(notification),
            ShellRequest::WorkspaceSwitcher(switcher_message) => {
                self.update_workspace_switcher(switcher_message)
            }
            ShellRequest::WindowPreference(preference) => self.update_window_preference(preference),
            ShellRequest::ChooseShellTheme(theme) => self.choose_shell_theme(theme),
            ShellRequest::AdoptStoredTheme(stored_theme) => self.adopt_stored_theme(stored_theme),
            ShellRequest::ScreenOffOverride(screen_off_override) => {
                self.update_panel_menus(PanelMenusMessage::BottomEnd(BottomEndMessage::Session(
                    SessionMenuMessage::IdlePause(IdlePauseMessage::ScreenOffOverridden(
                        screen_off_override,
                    )),
                )))
            }
            ShellRequest::QuietStatus(status) => self.publish_quiet_status(status),
            ShellRequest::AppearanceStatus(status) => self.follow_appearance_status(status),
            ShellRequest::HoverCard(hover) => self.update_hover_card(hover),
            ShellRequest::InspectRow(indicator) => {
                self.update_group_menus(GroupMenuMessage::InspectRow {
                    menu: GroupMenuTopic::from(&GroupPath::from(&indicator)),
                    indicator,
                })
            }
            ShellRequest::PanelPinChanged {
                indicator,
                panel_pin,
            } => {
                self.panel_alerts.record_panel_pin(&indicator, panel_pin);
                Task::none()
            }
            ShellRequest::AlertWatchChanged { indicator, watch } => {
                self.panel_alerts.record_watch(&indicator, watch);
                Task::none()
            }
        }
    }

    pub(crate) fn open_url(&mut self, url: String) -> Task<Message> {
        Task::batch([
            self.dismiss_popups(),
            compositor_request(
                &self.compositor_backend,
                CompositorRequest::Spawn(ProgramLaunch::new("xdg-open", [url])),
            ),
        ])
    }

    pub(crate) fn send_tray_command_with_activation_token(
        &self,
        command: TrayCommand,
    ) -> Task<Message> {
        let menu_output = self.hover_card.menu_output();
        let Some(menu_panel) = self.panels().find(|panel| panel.output == menu_output) else {
            return Task::done(tray_send_message(
                command,
                ActivationTokenOutcome::Unavailable,
            ));
        };
        let token_request = activation_token_request(menu_panel.surface);
        Task::batch([
            Task::done(Message::from(token_request.surface_request)),
            Task::future(token_request.token_arrival)
                .map(move |token| tray_send_message(command.clone(), token)),
        ])
    }

    pub(crate) fn focus_app_window<M: Send + 'static>(
        &self,
        focus: AppWindowFocus<M>,
        lift: fn(M) -> Message,
    ) -> Task<Message> {
        let Some(window) = self.window_placement.window_owned_by(&focus.owner) else {
            tracing::debug!(owner = ?focus.owner, "no single window owned by the app");
            return Task::done(lift(focus.unmatched));
        };
        compositor_request(
            &self.compositor_backend,
            CompositorRequest::FocusWindow(window),
        )
    }
}

fn tray_send_message(command: TrayCommand, token: ActivationTokenOutcome) -> Message {
    Message::PanelMenus(PanelMenusMessage::BottomEnd(BottomEndMessage::Session(
        SessionMenuMessage::Tray(TrayMessage::Send { command, token }),
    )))
}
