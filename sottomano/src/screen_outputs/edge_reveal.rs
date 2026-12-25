use std::collections::BTreeSet;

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
    Lingering(Instant),
}

impl EdgePointer {
    #[must_use]
    pub fn crossed(self, crossing: EdgeCrossing, now: Instant) -> Self {
        match (crossing, self) {
            (EdgeCrossing::Entered, _) => EdgePointer::Over,
            (EdgeCrossing::Exited, EdgePointer::Over) => EdgePointer::Lingering(now),
            (EdgeCrossing::Exited, EdgePointer::Away | EdgePointer::Lingering(_)) => self,
        }
    }

    #[must_use]
    pub fn held_after_switch(self, now: Instant) -> Self {
        match self {
            EdgePointer::Over => EdgePointer::Over,
            EdgePointer::Away | EdgePointer::Lingering(_) => EdgePointer::Lingering(now),
        }
    }

    #[must_use]
    pub fn hide_elapsed(self, elapsed_lingering: Instant) -> Self {
        match self {
            EdgePointer::Lingering(lingering_since) if lingering_since == elapsed_lingering => {
                EdgePointer::Away
            }
            EdgePointer::Away | EdgePointer::Over | EdgePointer::Lingering(_) => self,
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
        | (_, EdgePointer::Over | EdgePointer::Lingering(_), _)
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
        let EdgePointer::Lingering(lingering_since) = *pointer else {
            return Task::none();
        };
        let hide_delay = self.config.desktop_panels.edge_reveal.hide_delay;
        Task::future(async move {
            sleep(hide_delay).await;
            Message::EdgeHideElapsed {
                window,
                position,
                lingering_since,
            }
        })
    }

    pub fn hold_sidebars_after_switch(
        &mut self,
        switched_outputs: &BTreeSet<String>,
    ) -> Task<Message> {
        let now = self.clock.instant;
        let held_sidebars: Vec<Id> = self
            .surfaces
            .iter()
            .filter(|(_, surface)| switched_outputs.contains(&surface.output))
            .map(|(window, _)| *window)
            .filter(|window| self.edge_pointers.contains_key(window))
            .collect();
        let stay_open_after_switch = self.config.workspace_switcher.stay_open_after_switch;
        Task::batch(held_sidebars.into_iter().filter_map(|window| {
            let pointer = self
                .edge_pointers
                .get_mut(&window)?
                .edge_mut(Position::Left);
            *pointer = pointer.held_after_switch(now);
            let EdgePointer::Lingering(lingering_since) = *pointer else {
                return None;
            };
            Some(Task::future(async move {
                sleep(stay_open_after_switch).await;
                Message::EdgeHideElapsed {
                    window,
                    position: Position::Left,
                    lingering_since,
                }
            }))
        }))
    }

    pub fn elapse_edge_hide(
        &mut self,
        window: Id,
        position: Position,
        lingering_since: Instant,
    ) -> Task<Message> {
        if let Some(pointers) = self.edge_pointers.get_mut(&window) {
            let pointer = pointers.edge_mut(position);
            *pointer = pointer.hide_elapsed(lingering_since);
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
        let lingering_since = moment(0);
        let left = EdgePointer::Away
            .crossed(EdgeCrossing::Entered, lingering_since)
            .crossed(EdgeCrossing::Exited, lingering_since);
        assert_eq!(hidden_layer_showing(left), EdgeShowing::Full);
        assert_eq!(
            hidden_layer_showing(left.hide_elapsed(lingering_since)),
            EdgeShowing::Resting
        );
    }

    #[test]
    fn returning_before_the_delay_keeps_the_layer_shown() {
        let lingering_since = moment(0);
        let returned =
            EdgePointer::Lingering(lingering_since).crossed(EdgeCrossing::Entered, moment(10));
        assert_eq!(returned.hide_elapsed(lingering_since), EdgePointer::Over);
    }

    #[test]
    fn a_stale_hide_does_not_end_a_later_departure() {
        let first_departure = moment(0);
        let later_departure = moment(50);
        let left_again = EdgePointer::Lingering(first_departure)
            .crossed(EdgeCrossing::Entered, moment(20))
            .crossed(EdgeCrossing::Exited, later_departure);
        assert_eq!(
            left_again.hide_elapsed(first_departure),
            EdgePointer::Lingering(later_departure)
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

    #[test]
    fn a_workspace_switch_holds_a_resting_sidebar_until_its_hold_elapses() {
        let switched_at = moment(0);
        let held = EdgePointer::Away.held_after_switch(switched_at);
        assert_eq!(
            edge_showing(EdgeRestingForm::Hidden, held, EdgeAnchoring::Unanchored),
            EdgeShowing::Full
        );
        assert_eq!(held.hide_elapsed(switched_at), EdgePointer::Away);
    }

    #[test]
    fn a_later_switch_outlasts_the_hold_of_an_earlier_one() {
        let first_switch = moment(0);
        let second_switch = moment(400);
        let held = EdgePointer::Away
            .held_after_switch(first_switch)
            .held_after_switch(second_switch);
        assert_eq!(held.hide_elapsed(first_switch), held);
    }

    #[test]
    fn a_switch_leaves_a_hovered_sidebar_hovered() {
        assert_eq!(
            EdgePointer::Over.held_after_switch(moment(0)),
            EdgePointer::Over
        );
    }
}
