use iced::Task;
use sottomano_menus::{
    group_menus::menu_node_entries::PressDismissal,
    panel_menus::{
        window_menu_bar,
        window_menu_bar::{WindowMenuBarInteraction, WindowMenuBarMessage, WindowMenuBarRequest},
    },
};
use sottomano_surfaces::background_runtime::background_work::logged_failure_task;

use crate::{
    desktop_shell::{DesktopBusLink, DesktopShell},
    shell_message::Message,
};

impl DesktopShell {
    pub(crate) fn update_window_menu_bar(&mut self, msg: WindowMenuBarMessage) -> Task<Message> {
        let action = self.panel_contents.window_menu_bar.update(msg);
        self.run_window_menu_bar_action(action)
    }

    pub(crate) fn interact_window_menu_bar(
        &mut self,
        interaction: WindowMenuBarInteraction,
    ) -> Task<Message> {
        let action = self.panel_contents.window_menu_bar.interact(interaction);
        self.run_window_menu_bar_action(action)
    }

    fn run_window_menu_bar_action(&mut self, action: window_menu_bar::Action) -> Task<Message> {
        match action {
            window_menu_bar::Action::None => Task::none(),
            window_menu_bar::Action::Run(task) => task.map(Message::WindowMenuBar),
            window_menu_bar::Action::Activate { request, dismissal } => {
                let activation = self.send_window_menu_bar_request(request);
                match dismissal {
                    PressDismissal::ClosesMenu => Task::batch([self.dismiss_menu(), activation]),
                    PressDismissal::KeepsMenuOpen => activation,
                }
            }
        }
    }

    fn send_window_menu_bar_request(&self, request: WindowMenuBarRequest) -> Task<Message> {
        let DesktopBusLink::Connected(buses) = &self.desktop_buses else {
            return Task::none();
        };
        logged_failure_task(
            format!("window menu bar: {request:?}"),
            request.send(buses.session.clone()),
        )
    }
}
