use iced::Task;
use sottomano_app_integration::terminal::shell_reports::MenuHintRequest;
use sottomano_compositor_model::{
    compositor_backend::CompositorBackend, compositor_window_facts::WorkspaceOutput,
};
use sottomano_surfaces::{
    hover_cards::{
        HoverTarget,
        hover_card_transition::CardRetention,
        menu_key_hints::{HintModifiers, MenuHints},
    },
    menu_handles::{group_menu_topic::GroupMenuTopic, node_key::NodeKey},
};

use crate::{desktop_shell::DesktopShell, shell_message::Message};

impl<Backend: CompositorBackend> DesktopShell<Backend> {
    pub(crate) fn follow_menu_hint_request(&mut self, request: MenuHintRequest) -> Task<Message> {
        self.hover_card.menu_hints = match request {
            MenuHintRequest::Show => {
                let Some(WorkspaceOutput::Assigned(output)) = self
                    .compositor
                    .focused_workspace()
                    .map(|workspace| workspace.output.clone())
                else {
                    return Task::none();
                };
                MenuHints::Shown { output }
            }
            MenuHintRequest::Hide => MenuHints::Hidden,
        };
        Task::none()
    }

    pub(crate) fn follow_hint_modifiers(&mut self, hint_modifiers: HintModifiers) {
        self.hover_card.menu_hints =
            match hint_modifiers {
                HintModifiers::Released => MenuHints::Hidden,
                HintModifiers::Held => match &self.hover_card.menu_hints {
                    MenuHints::Shown { output } => MenuHints::Shown {
                        output: output.clone(),
                    },
                    MenuHints::Hidden => {
                        let Some(current) =
                            self.hover_card.menu.transition.current().filter(|current| {
                                current.retention == CardRetention::UntilDismissed
                            })
                        else {
                            return;
                        };
                        MenuHints::Shown {
                            output: current.placement.output.clone(),
                        }
                    }
                },
            };
    }

    pub(crate) fn toggle_hinted_topic(&mut self, topic: GroupMenuTopic) -> Task<Message> {
        let MenuHints::Shown { output } = &self.hover_card.menu_hints else {
            return Task::none();
        };
        let target = HoverTarget::Node(NodeKey::Menu(topic));
        let Some(parent) = self
            .hover_card
            .laid_out_anchors
            .live_anchor_edge(output, &target)
            .cloned()
        else {
            return Task::none();
        };
        self.toggle_menu_at_edge(&parent, target)
    }
}
