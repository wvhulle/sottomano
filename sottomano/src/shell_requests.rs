use iced::Task;
use sottomano_compositor_model::compositor_requests::CompositorRequest;
use sottomano_menus::{
    group_indicators::app_window_focus::AppWindowFocus,
    group_menus::group_menu_state::GroupMenuMessage,
    panel_menus::{
        agenda_menu::quiet_schedule_group::quiet_window::QuietPhase,
        appearance_adoption::PresetAdoption,
        menu_routing::{PanelMenusBusRequest, PanelMenusInteraction, PanelMenusMessage},
        menu_update::{MenuUpdate, ShellRequest},
        session_menu::{menu_routing::SessionMenuMessage, tray_group::TrayMessage},
        settings_menu::{
            appearance_presets::AppearancePreset, layer_appearance_controls::AppearanceMessage,
        },
    },
};
use sottomano_surfaces::{
    background_runtime::{
        background_work::compositor_request,
        layer_surfaces::{ActivationTokenOutcome, activation_token_request},
    },
    notification_toasts::ToastContext,
};
use sottomano_system_commands::desktop_windows_apps::status_notifier_tray_activation::TrayCommand;
use sottomano_system_readings::{
    blocking_background_work::blocking, desktop_windows_apps::window_edge_placement,
    system_protocol_clients::shell_command_output::blocking::run,
};

use crate::{
    desktop_shell::{DesktopBusLink, DesktopShell},
    shell_message::Message,
};

impl DesktopShell {
    pub(crate) fn update_panel_menus(&mut self, message: PanelMenusMessage) -> Task<Message> {
        let menu_update = self
            .panel_contents
            .panel_menus
            .update(message, &self.config, self.clock);
        self.apply_menu_update(menu_update)
    }

    pub(crate) fn interact_panel_menus(
        &mut self,
        interaction: PanelMenusInteraction,
    ) -> Task<Message> {
        let menu_update = match PanelMenusBusRequest::try_from(interaction) {
            Ok(bus_request) => {
                let DesktopBusLink::Connected(buses) = &self.desktop_buses else {
                    return Task::none();
                };
                self.panel_contents.panel_menus.on_buses(
                    bus_request,
                    buses,
                    &self.config,
                    self.clock,
                )
            }
            Err(local_interaction) => self.panel_contents.panel_menus.interact(
                local_interaction,
                &self.config,
                self.clock,
            ),
        };
        self.apply_menu_update(menu_update)
    }

    pub(crate) fn adopt_appearance_preset(&mut self, preset: AppearancePreset) -> Task<Message> {
        let menu_appearance = self.panel_contents.group_menus.layer.appearance();
        let PresetAdoption {
            panel_menus_update,
            menu_appearance: adopted_menu_appearance,
        } = self.panel_contents.panel_menus.adopt_appearance_preset(
            preset,
            menu_appearance,
            &self.config,
            self.clock,
        );
        Task::batch([
            self.apply_menu_update(panel_menus_update),
            self.update_group_menus(GroupMenuMessage::Appearance(AppearanceMessage::Adopted(
                adopted_menu_appearance,
            ))),
        ])
    }

    fn apply_menu_update(&mut self, menu_update: MenuUpdate<PanelMenusMessage>) -> Task<Message> {
        let MenuUpdate {
            task,
            notices,
            requests,
        } = menu_update;
        let notice_task = if notices.is_empty() {
            Task::none()
        } else {
            Task::done(Message::ShellNotices(notices))
        };
        let request_tasks: Vec<Task<Message>> = requests
            .into_iter()
            .map(|request| self.run_shell_request(request))
            .collect();
        Task::batch(
            [task.map(Message::PanelMenus), notice_task]
                .into_iter()
                .chain(request_tasks),
        )
    }

    fn run_shell_request(&mut self, request: ShellRequest<PanelMenusMessage>) -> Task<Message> {
        match request {
            ShellRequest::FocusAppWindow(focus) => {
                self.focus_app_window(focus, Message::PanelMenus)
            }
            ShellRequest::Compositor(request) => compositor_request(request),
            ShellRequest::RequestIcons => self.request_icons(),
            ShellRequest::ReflowToasts => self.reflow_toasts(),
            ShellRequest::ReservePanelSpace => self.reserve(),
            ShellRequest::DismissMenu => self.dismiss_menu(),
            ShellRequest::SendTrayCommand(command) => {
                self.send_tray_command_with_activation_token(command)
            }
            ShellRequest::ReleaseHeldToasts => self
                .notifications
                .release_held(&ToastContext::new(
                    &self.compositor,
                    self.panel_contents.output_windows.window_processes(),
                    &self.config,
                    self.panel_contents.panel_menus.notification_settings(),
                    QuietPhase::Inactive,
                    self.clock,
                ))
                .map(Message::from),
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
        let placement = window_edge_placement::Placement::derive(&self.compositor);
        let Some(window) = placement.window_owned_by(&focus.owner) else {
            tracing::debug!("no single window owned by {:?}", focus.owner);
            return Task::done(lift(focus.unmatched));
        };
        compositor_request(CompositorRequest::FocusWindow(window))
    }
}

fn tray_send_message(command: TrayCommand, token: ActivationTokenOutcome) -> Message {
    Message::PanelMenus(PanelMenusMessage::Session(SessionMenuMessage::Tray(
        TrayMessage::Send { command, token },
    )))
}
