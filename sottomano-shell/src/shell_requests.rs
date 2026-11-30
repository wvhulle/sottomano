use iced::Task;
use sottomano_widgets::{
    background_runtime::background_work::compositor_request,
    group_menus::group_menu_state::GroupMenuMessage,
    notification_toasts::ToastContext,
    panel_menus::{
        agenda_menu::quiet_schedule_group::quiet_window::QuietPhase,
        appearance_adoption::PresetAdoption,
        menu_routing::{PanelMenusBusRequest, PanelMenusInteraction, PanelMenusMessage},
        menu_update::{MenuUpdate, ShellRequest},
        settings_menu::{
            appearance_presets::AppearancePreset, layer_appearance_controls::AppearanceMessage,
        },
    },
};

use crate::{
    desktop_shell::{DesktopBusLink, DesktopShell},
    shell_message::Message,
};

impl DesktopShell {
    pub(crate) fn update_panel_menus(&mut self, message: PanelMenusMessage) -> Task<Message> {
        let menu_update =
            self.indicator_groups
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
                self.indicator_groups.panel_menus.on_buses(
                    bus_request,
                    buses,
                    &self.config,
                    self.clock,
                )
            }
            Err(local_interaction) => self.indicator_groups.panel_menus.interact(
                local_interaction,
                &self.config,
                self.clock,
            ),
        };
        self.apply_menu_update(menu_update)
    }

    pub(crate) fn adopt_appearance_preset(&mut self, preset: AppearancePreset) -> Task<Message> {
        let menu_appearance = self.indicator_groups.group_menus.layer.appearance();
        let PresetAdoption {
            panel_menus_update,
            menu_appearance: adopted_menu_appearance,
        } = self.indicator_groups.panel_menus.adopt_appearance_preset(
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
                    &self.config,
                    self.indicator_groups.panel_menus.notification_settings(),
                    QuietPhase::Inactive,
                    self.clock,
                ))
                .map(Message::from),
        }
    }
}
