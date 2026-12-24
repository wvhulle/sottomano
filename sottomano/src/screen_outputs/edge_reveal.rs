use corredo::drag_reorder::ActiveDrag;
use iced::{Task, time::Instant, window::Id};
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EdgePointer {
    #[default]
    Away,
    Over,
    LeftAt(Instant),
}

impl EdgePointer {
    #[must_use]
    pub fn crossed(self, crossing: EdgeCrossing, now: Instant) -> Self {
        match (crossing, self) {
            (EdgeCrossing::Entered, _) => EdgePointer::Over,
            (EdgeCrossing::Exited, EdgePointer::Over) => EdgePointer::LeftAt(now),
            (EdgeCrossing::Exited, EdgePointer::Away | EdgePointer::LeftAt(_)) => self,
        }
    }

    #[must_use]
    pub fn hide_elapsed(self, elapsed_departure: Instant) -> Self {
        match self {
            EdgePointer::LeftAt(left_at) if left_at == elapsed_departure => EdgePointer::Away,
            EdgePointer::Away | EdgePointer::Over | EdgePointer::LeftAt(_) => self,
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
    pointer: EdgePointer,
    anchoring: EdgeAnchoring,
) -> EdgeShowing {
    match (resting_form, pointer, anchoring) {
        (EdgeRestingForm::Shown, _, _)
        | (_, EdgePointer::Over | EdgePointer::LeftAt(_), _)
        | (_, _, EdgeAnchoring::Anchored) => EdgeShowing::Full,
        (
            EdgeRestingForm::Compact | EdgeRestingForm::Hidden,
            EdgePointer::Away,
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
            .screen_edge_group
            .edge_layers
    }

    fn edge_anchoring(&self, window: Id, position: Position) -> EdgeAnchoring {
        let dragging_here = matches!(
            self.pointer_drag,
            PointerDrag::Dragging(ActiveDrag { surface, .. }) if surface == window
        );
        let popup_here = self.surfaces.get(&window).is_some_and(|surface| {
            [
                self.hover_card.menu.transition.placement(),
                self.hover_card.tooltip.transition.placement(),
            ]
            .into_iter()
            .flatten()
            .any(|placement| placement.output == surface.output && placement.position == position)
        });
        if dragging_here || popup_here {
            EdgeAnchoring::Anchored
        } else {
            EdgeAnchoring::Unanchored
        }
    }

    #[must_use]
    pub(crate) fn edge_showing(&self, window: Id, position: Position) -> EdgeShowing {
        let pointer = self
            .edge_pointers
            .get(&window)
            .map_or(EdgePointer::Away, |pointers| *pointers.edge(position));
        edge_showing(
            self.edge_layer_behaviours().edge(position).resting_form,
            pointer,
            self.edge_anchoring(window, position),
        )
    }

    pub fn cross_edge(
        &mut self,
        window: Id,
        position: Position,
        crossing: EdgeCrossing,
    ) -> Task<Message> {
        let Some(pointers) = self.edge_pointers.get_mut(&window) else {
            return Task::none();
        };
        let pointer = pointers.edge_mut(position);
        *pointer = pointer.crossed(crossing, self.clock.instant);
        let EdgePointer::LeftAt(left_at) = *pointer else {
            return Task::none();
        };
        let hide_delay = self.config.desktop_panels.edge_reveal.hide_delay;
        Task::future(async move {
            sleep(hide_delay).await;
            Message::EdgeHideElapsed {
                window,
                position,
                left_at,
            }
        })
    }

    pub fn elapse_edge_hide(
        &mut self,
        window: Id,
        position: Position,
        left_at: Instant,
    ) -> Task<Message> {
        if let Some(pointers) = self.edge_pointers.get_mut(&window) {
            let pointer = pointers.edge_mut(position);
            *pointer = pointer.hide_elapsed(left_at);
        }
        Task::none()
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    fn moment(offset_ms: u64) -> Instant {
        Instant::now() + Duration::from_millis(offset_ms)
    }

    fn hidden_layer_showing(pointer: EdgePointer) -> EdgeShowing {
        edge_showing(EdgeRestingForm::Hidden, pointer, EdgeAnchoring::Unanchored)
    }

    #[test]
    fn a_layer_rests_once_the_hide_delay_after_leaving_elapses() {
        let left_at = moment(0);
        let left = EdgePointer::Away
            .crossed(EdgeCrossing::Entered, left_at)
            .crossed(EdgeCrossing::Exited, left_at);
        assert_eq!(hidden_layer_showing(left), EdgeShowing::Full);
        assert_eq!(
            hidden_layer_showing(left.hide_elapsed(left_at)),
            EdgeShowing::Resting
        );
    }

    #[test]
    fn returning_before_the_delay_keeps_the_layer_shown() {
        let left_at = moment(0);
        let returned = EdgePointer::LeftAt(left_at).crossed(EdgeCrossing::Entered, moment(10));
        assert_eq!(returned.hide_elapsed(left_at), EdgePointer::Over);
    }

    #[test]
    fn a_stale_hide_does_not_end_a_later_departure() {
        let first_departure = moment(0);
        let later_departure = moment(50);
        let left_again = EdgePointer::LeftAt(first_departure)
            .crossed(EdgeCrossing::Entered, moment(20))
            .crossed(EdgeCrossing::Exited, later_departure);
        assert_eq!(
            left_again.hide_elapsed(first_departure),
            EdgePointer::LeftAt(later_departure)
        );
    }

    #[test]
    fn a_popup_anchored_on_the_edge_holds_the_layer_shown() {
        assert_eq!(
            edge_showing(
                EdgeRestingForm::Compact,
                EdgePointer::Away,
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
                EdgePointer::Away,
                EdgeAnchoring::Unanchored
            ),
            EdgeShowing::Full
        );
    }
}
