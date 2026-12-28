use iced::Task;
use sottomano_compositor_model::compositor_backend::CompositorBackend;
use sottomano_panel_menus::panel_menus::{
    window_menu_bar,
    window_menu_bar::{
        WindowMenuBarInteraction, WindowMenuBarMessage, WindowMenuBarRequest,
        menu_bar_switch_group::WindowMenuBarSwitchMessage,
    },
};
use sottomano_panel_nodes::{
    group_indicators::node_tree::{BusLink, NodeAction},
    group_menus::menu_node_entries::PressDismissal,
};
use sottomano_surfaces::background_runtime::background_work::logged_failure_task;

use crate::{desktop_shell::DesktopShell, shell_message::Message};

impl<Backend: CompositorBackend> DesktopShell<Backend> {
    #[tracing::instrument(level = "trace", skip_all)]
    pub(crate) fn update_window_menu_bar(&mut self, msg: WindowMenuBarMessage) -> Task<Message> {
        let action = self
            .panel_contents
            .window_menu_bar
            .update(msg, &self.config, self.clock);
        self.run_window_menu_bar_action(action)
    }

    pub(crate) fn interact_window_menu_bar(
        &mut self,
        interaction: WindowMenuBarInteraction,
    ) -> Task<Message> {
        let action =
            self.panel_contents
                .window_menu_bar
                .interact(interaction, &self.config, self.clock);
        self.run_window_menu_bar_action(action)
    }

    fn run_window_menu_bar_action(&mut self, action: window_menu_bar::Action) -> Task<Message> {
        match action {
            window_menu_bar::Action::None => Task::none(),
            window_menu_bar::Action::Run(task) => task.map(Message::WindowMenuBar),
            window_menu_bar::Action::Switch(action) => switch_task(action),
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
        let BusLink::Connected(session_bus) = &self.session_bus else {
            return Task::none();
        };
        logged_failure_task(
            format!("window menu bar: {request:?}"),
            request.send(session_bus.connection.clone()),
        )
    }
}

fn switch_task(action: NodeAction<WindowMenuBarSwitchMessage>) -> Task<Message> {
    match action {
        NodeAction::Run(task) => {
            task.map(|message| Message::WindowMenuBar(WindowMenuBarMessage::Switch(message)))
        }
        NodeAction::Notify(notice) => Task::done(Message::ShellNotices(vec![notice])),
        NodeAction::Batch(actions) => Task::batch(actions.into_iter().map(switch_task)),
        NodeAction::None
        | NodeAction::Alerts(_)
        | NodeAction::Raised(_)
        | NodeAction::NotifyWithActions(_)
        | NodeAction::Shell(_) => Task::none(),
    }
}
