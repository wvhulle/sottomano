use std::collections::HashMap;

use iced::Task;
use sottomano_compositor_model::{compositor_backend::CompositorBackend, compositor_output_facts};

use crate::{desktop_shell::DesktopShell, shell_message::Message};

impl<Backend: CompositorBackend> DesktopShell<Backend> {
    #[tracing::instrument(level = "trace", skip_all)]
    pub(crate) fn adopt_outputs(
        &mut self,
        outputs: HashMap<String, compositor_output_facts::OutputInfo>,
    ) -> Task<Message> {
        self.outputs = outputs;
        self.reflow_toasts()
    }

    pub(crate) fn reflow_toasts(&mut self) -> Task<Message> {
        self.notifications
            .on_compositor_changed(&self.window_placement, &self.config, self.clock.instant)
            .map(Message::from)
    }
}
