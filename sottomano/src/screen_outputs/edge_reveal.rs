use corredo::drag_reorder::ActiveDrag;
use iced::{Task, task::Handle, window::Id};
use sottomano_compositor_model::compositor_backend::CompositorBackend;
use sottomano_panel_nodes::edge_layer_behaviour::{EdgeLayerBehaviours, EdgeRestingForm};
use sottomano_surfaces::desktop_panels::pointer_drag::PointerDrag;
use sottomano_toml_config::screen_edges::Position;
use tokio::time::sleep;

use crate::{desktop_shell::DesktopShell, shell_message::Message};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EdgeCrossing {
    Entered,
    Exited,
}

#[derive(Debug, Default)]
pub enum EdgePointer {
    #[default]
    Away,
    Over,
    Lingering {
        _hide_timer: Handle,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EdgePresence {
    Away,
    Near,
}

impl EdgePointer {
    fn presence(&self) -> EdgePresence {
        match self {
            EdgePointer::Away => EdgePresence::Away,
            EdgePointer::Over | EdgePointer::Lingering { .. } => EdgePresence::Near,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EdgeAnchoring {
    Anchored,
    Unanchored,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EdgeShowing {
    Full,
    Resting,
}

#[must_use]
pub fn edge_showing(
    resting_form: EdgeRestingForm,
    presence: EdgePresence,
    anchoring: EdgeAnchoring,
) -> EdgeShowing {
    match (resting_form, presence, anchoring) {
        (EdgeRestingForm::Shown, _, _)
        | (_, EdgePresence::Near, _)
        | (_, _, EdgeAnchoring::Anchored) => EdgeShowing::Full,
        (
            EdgeRestingForm::Compact | EdgeRestingForm::Hidden,
            EdgePresence::Away,
            EdgeAnchoring::Unanchored,
        ) => EdgeShowing::Resting,
    }
}

impl<Backend: CompositorBackend> DesktopShell<Backend> {
    #[must_use]
    pub(crate) fn edge_layer_behaviours(&self) -> EdgeLayerBehaviours {
        self.panel_contents
            .panel_menus
            .bottom_start
            .settings
            .shell_settings
            .screen_edge
            .edge_layers
    }

    fn edge_anchoring(&self, window: Id, position: Position) -> EdgeAnchoring {
        let dragging_here = matches!(
            self.pointer_drag,
            PointerDrag::Dragging(ActiveDrag { surface, .. }) if surface == window
        );
        let held_here = self.surfaces.get(&window).is_some_and(|surface| {
            let popup_here = [
                self.hover_card.menu.transition.placement(),
                self.hover_card.tooltip.transition.placement(),
            ]
            .into_iter()
            .flatten()
            .any(|placement| placement.output == surface.output && placement.position == position);
            let switching_here = position == Position::Left
                && self
                    .workspace_switcher
                    .switch_holds
                    .contains_key(&surface.output);
            popup_here || switching_here
        });
        if dragging_here || held_here {
            EdgeAnchoring::Anchored
        } else {
            EdgeAnchoring::Unanchored
        }
    }

    #[must_use]
    pub(crate) fn edge_showing(&self, window: Id, position: Position) -> EdgeShowing {
        let presence = self
            .edge_pointers
            .get(&window)
            .map_or(EdgePresence::Away, |pointers| {
                pointers.edge(position).presence()
            });
        edge_showing(
            self.edge_layer_behaviours().edge(position).resting_form,
            presence,
            self.edge_anchoring(window, position),
        )
    }

    pub fn cross_edge(
        &mut self,
        window: Id,
        position: Position,
        crossing: EdgeCrossing,
    ) -> Task<Message> {
        let hide_delay = self.config.desktop_panels.edge_reveal.hide_delay;
        let Some(pointers) = self.edge_pointers.get_mut(&window) else {
            return Task::none();
        };
        let pointer = pointers.edge_mut(position);
        match (crossing, &*pointer) {
            (EdgeCrossing::Entered, _) => {
                *pointer = EdgePointer::Over;
                Task::none()
            }
            (EdgeCrossing::Exited, EdgePointer::Over) => {
                let (hide_elapsed, hide_timer) = Task::future(sleep(hide_delay))
                    .map(move |()| Message::EdgeHideElapsed { window, position })
                    .abortable();
                *pointer = EdgePointer::Lingering {
                    _hide_timer: hide_timer.abort_on_drop(),
                };
                hide_elapsed
            }
            (EdgeCrossing::Exited, EdgePointer::Away | EdgePointer::Lingering { .. }) => {
                Task::none()
            }
        }
    }

    pub fn elapse_edge_hide(&mut self, window: Id, position: Position) -> Task<Message> {
        if let Some(pointers) = self.edge_pointers.get_mut(&window) {
            *pointers.edge_mut(position) = EdgePointer::Away;
        }
        Task::none()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hidden_layer_shows_while_the_pointer_is_near() {
        assert_eq!(
            edge_showing(
                EdgeRestingForm::Hidden,
                EdgePresence::Near,
                EdgeAnchoring::Unanchored
            ),
            EdgeShowing::Full
        );
    }

    #[test]
    fn a_hidden_layer_rests_once_the_pointer_is_away() {
        assert_eq!(
            edge_showing(
                EdgeRestingForm::Hidden,
                EdgePresence::Away,
                EdgeAnchoring::Unanchored
            ),
            EdgeShowing::Resting
        );
    }

    #[test]
    fn an_anchored_popup_or_switch_holds_the_layer_shown() {
        assert_eq!(
            edge_showing(
                EdgeRestingForm::Compact,
                EdgePresence::Away,
                EdgeAnchoring::Anchored
            ),
            EdgeShowing::Full
        );
    }

    #[test]
    fn a_shown_layer_never_rests() {
        assert_eq!(
            edge_showing(
                EdgeRestingForm::Shown,
                EdgePresence::Away,
                EdgeAnchoring::Unanchored
            ),
            EdgeShowing::Full
        );
    }
}
