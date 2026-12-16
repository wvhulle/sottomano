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
};
use sottomano_panel_menus::panel_menus::{
    appearance_adoption::PresetAdoption, menu_routing::PanelMenusMessage,
};
use sottomano_panel_nodes::{
    appearance_presets::AppearancePreset,
    group_indicators::{app_window_focus::AppWindowFocus, node_tree::NodeAction},
    group_menus::group_menu_state::{GroupMenuMessage, family_topic},
    layer_appearance_controls::AppearanceMessage,
    menu_update::ShellRequest,
};
use sottomano_surfaces::background_runtime::{
    background_work::{compositor_request, logged_compositor_request},
    layer_surfaces::{ActivationTokenOutcome, activation_token_request},
};
use sottomano_system_commands::desktop_windows_apps::status_notifier_tray_activation::TrayCommand;
use sottomano_system_readings::{
    blocking_background_work::blocking,
    system_protocol_clients::shell_command_output::blocking::run,
};

use crate::{desktop_shell::DesktopShell, shell_message::Message};

impl<Backend: CompositorBackend> DesktopShell<Backend> {
    #[tracing::instrument(level = "trace", skip_all)]
    pub(crate) fn update_panel_menus(&mut self, message: PanelMenusMessage) -> Task<Message> {
        let action = self
            .panel_contents
            .panel_menus
            .update(message, &self.config, self.clock);
        self.apply_node_action(action)
    }

    pub(crate) fn adopt_appearance_preset(&mut self, preset: AppearancePreset) -> Task<Message> {
        let menu_appearance = self.panel_contents.group_menus.layer.appearance();
        let PresetAdoption {
            panel_menus_action,
            menu_appearance: adopted_menu_appearance,
        } = self.panel_contents.panel_menus.adopt_appearance_preset(
            preset,
            menu_appearance,
            &self.config,
            self.clock,
        );
        Task::batch([
            self.apply_node_action(panel_menus_action),
            self.update_group_menus(GroupMenuMessage::Appearance(AppearanceMessage::Adopted(
                adopted_menu_appearance,
            ))),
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
            NodeAction::Notify(notice) => Task::done(Message::ShellNotices(vec![notice])),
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
            ShellRequest::RequestIcons => self.request_icons(),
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
            ShellRequest::AppLauncher(launcher_message) => {
                self.update_app_launcher(launcher_message)
            }
            ShellRequest::ApplyAppearancePreset(preset) => self.adopt_appearance_preset(preset),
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
                    menu: family_topic(indicator.group.family),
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
        }
    }

    pub(crate) fn open_url(&mut self, url: String) -> Task<Message> {
        Task::batch([
            self.dismiss_popups(),
            Task::future(blocking("open url", move || {
                if let Err(open_failure) = run("xdg-open", &[&url]) {
                    tracing::warn!("opening {url}: {open_failure}");
                }
            }))
            .discard(),
        ])
    }

    pub(crate) fn send_tray_command_with_activation_token(
        &self,
        command: TrayCommand,
    ) -> Task<Message> {
        let menu_output = self.menu_output();
        let Some((panel_surface, _)) = self
            .panels()
            .find(|(_, panel_output)| *panel_output == menu_output)
        else {
            return Task::done(tray_send_message(
                command,
                ActivationTokenOutcome::Unavailable,
            ));
        };
        let token_request = activation_token_request(panel_surface);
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
            tracing::debug!("no single window owned by {:?}", focus.owner);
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
