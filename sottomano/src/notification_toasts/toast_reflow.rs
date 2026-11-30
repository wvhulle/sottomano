use std::collections::HashMap;

use iced::Task;
use sottomano_compositor_model::compositor_output_facts;
use sottomano_system_readings::desktop_windows_apps::window_edge_placement;

use crate::{desktop_shell::DesktopShell, shell_message::Message};

impl DesktopShell {
    pub(crate) fn adopt_outputs(
        &mut self,
        outputs: HashMap<String, compositor_output_facts::OutputInfo>,
    ) -> Task<Message> {
        self.outputs = outputs;
        self.reflow_toasts()
    }

    pub(crate) fn reflow_toasts(&mut self) -> Task<Message> {
        let placement = window_edge_placement::Placement::derive(&self.compositor);
        self.notifications
            .on_compositor_changed(
                &placement,
                &self.config,
                self.panel_contents.panel_menus.notification_settings(),
                self.clock.instant,
            )
            .map(Message::from)
    }
}
