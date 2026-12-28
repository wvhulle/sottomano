use std::collections::BTreeMap;

use corredo::transitions::ExpansionState;
use iced::{
    Rectangle, Task,
    time::{Duration, Instant},
    window::Id,
};
use iced_exwlshell::reexport::KeyboardInteractivity;

use crate::{
    background_runtime::layer_surfaces::{PanelEdge, SurfaceRequest},
    hover_cards::{
        HoverCardMessage, HoverTarget, PopupKind, WidgetAnchor,
        hover_card_body::shown_hover_card::ShownHoverCard,
        hover_card_transition::{CardRetention, Departure},
        laid_out_anchors::{AnchorVisibility, LaidOutAnchors, WidgetLiveness},
        menu_key_hints::MenuHints,
    },
};

mod hover_card_rendering;
mod popup_slot;

pub use hover_card_rendering::{CascadingMenu, HoverCardSurfaceStyle};
pub use popup_slot::{PendingSwitch, PopupSlot};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HideSchedule {
    #[default]
    Unscheduled,
    DueAt(Instant),
}

impl HideSchedule {
    #[must_use]
    pub fn elapsed_by(self, now: Instant) -> bool {
        match self {
            HideSchedule::DueAt(due) => due <= now,
            HideSchedule::Unscheduled => false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HideDue {
    pub kind: PopupKind,
    pub due: Instant,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum KeyboardGrab {
    #[default]
    Released,
    Held(Id),
}

#[derive(Default)]
pub struct HoverCardHost {
    pub tooltip: PopupSlot<ShownHoverCard>,
    pub menu: PopupSlot<()>,
    pub menu_hints: MenuHints,
    keyboard_grab: KeyboardGrab,
    pub laid_out_anchors: LaidOutAnchors,
    toast_cards_by_output: BTreeMap<String, Vec<Rectangle>>,
}

impl HoverCardHost {
    #[must_use]
    pub fn menu_output(&self) -> &str {
        self.menu
            .transition
            .placement()
            .map_or("", |placement| placement.output.as_str())
    }

    pub fn update(
        &mut self,
        message: HoverCardMessage,
        now: Instant,
        pointer_delay: Duration,
    ) -> Option<HideDue> {
        match message {
            HoverCardMessage::Exit { target } => self.exit(&target, now, pointer_delay),
            HoverCardMessage::EnterPopup(PopupKind::Tooltip) => {
                self.tooltip.enter_popup();
                None
            }
            HoverCardMessage::EnterPopup(PopupKind::Menu) => {
                self.menu.enter_popup();
                None
            }
            HoverCardMessage::ExitPopup(kind) => Some(HideDue {
                kind,
                due: match kind {
                    PopupKind::Tooltip => self.tooltip.exit_popup(now, pointer_delay),
                    PopupKind::Menu => self.menu.exit_popup(now, pointer_delay),
                },
            }),
            HoverCardMessage::ToastCardsLaidOut {
                output,
                toast_cards,
            } => {
                self.toast_cards_by_output.insert(output, toast_cards);
                None
            }
            HoverCardMessage::Anchor(_)
            | HoverCardMessage::OnSurface { .. }
            | HoverCardMessage::DismissHeldOpen
            | HoverCardMessage::ShownWidgetDropped(_)
            | HoverCardMessage::ConfirmShownWidgetDropped(_)
            | HoverCardMessage::SwitchIntentElapsed(_)
            | HoverCardMessage::MorphSettled(_) => None,
        }
    }

    pub fn defer_switch(
        &mut self,
        kind: PopupKind,
        parent: &PanelEdge,
        target: &HoverTarget,
        pointer_delay: Duration,
    ) -> Option<Task<HoverCardMessage>> {
        match kind {
            PopupKind::Tooltip => self
                .tooltip
                .defer_switch(kind, parent, target, pointer_delay),
            PopupKind::Menu => self.menu.defer_switch(kind, parent, target, pointer_delay),
        }
    }

    pub fn take_pending_switch(&mut self, kind: PopupKind) -> Option<PendingSwitch> {
        match kind {
            PopupKind::Tooltip => self.tooltip.take_pending_switch(&self.laid_out_anchors),
            PopupKind::Menu => self.menu.take_pending_switch(&self.laid_out_anchors),
        }
    }

    pub fn open(&mut self, kind: PopupKind, parent: &PanelEdge, target: HoverTarget) {
        match kind {
            PopupKind::Tooltip => {
                self.tooltip
                    .occupy(parent, target, CardRetention::UntilPointerLeaves);
            }
            PopupKind::Menu => {
                self.menu
                    .occupy(parent, target, CardRetention::UntilPointerLeaves);
            }
        }
    }

    pub fn open_menu_until_dismissed(&mut self, parent: &PanelEdge, target: HoverTarget) {
        self.menu
            .occupy(parent, target, CardRetention::UntilDismissed);
    }

    pub fn remember_anchor(
        &mut self,
        edge: &PanelEdge,
        widget_anchor: WidgetAnchor,
        now: Instant,
        pointer_delay: Duration,
    ) -> Option<HideDue> {
        let output = edge.output.as_str();
        let hidden = widget_anchor.visibility == AnchorVisibility::Hidden;
        let hid_the_tooltip = hidden && self.tooltip.shows_target_on(output, &widget_anchor.target);
        let hid_the_menu = hidden && self.menu.shows_target_on(output, &widget_anchor.target);
        self.laid_out_anchors.remember(edge, widget_anchor);
        if hid_the_menu {
            return Some(HideDue {
                kind: PopupKind::Menu,
                due: self.menu.leave_after_delay(now, pointer_delay),
            });
        }
        hid_the_tooltip.then(|| HideDue {
            kind: PopupKind::Tooltip,
            due: self.tooltip.leave_after_delay(now, pointer_delay),
        })
    }

    #[must_use]
    pub fn presence_on(&self, output: &str) -> HoverCardPresence {
        if self.tooltip.presence_on(output) == HoverCardPresence::OnThisOutput
            || self.menu.presence_on(output) == HoverCardPresence::OnThisOutput
        {
            HoverCardPresence::OnThisOutput
        } else {
            HoverCardPresence::Elsewhere
        }
    }

    #[must_use]
    pub fn hover_effect(&self, target: &HoverTarget, output: &str) -> HoverEffect {
        if self.menu.transition.shown_retention() == CardRetention::UntilDismissed
            && self.menu.presence_on(output) == HoverCardPresence::OnThisOutput
            && self.menu.target() != Some(target)
        {
            HoverEffect::SwitchesMenu
        } else {
            HoverEffect::KeepsMenu
        }
    }

    #[must_use]
    pub fn menu_expansion(&self, target: &HoverTarget, output: &str) -> ExpansionState {
        if self.menu.target() == Some(target)
            && self.menu.presence_on(output) == HoverCardPresence::OnThisOutput
        {
            ExpansionState::Expanded
        } else {
            ExpansionState::Collapsed
        }
    }

    #[must_use]
    pub fn menu_anchor(&self) -> Option<Rectangle> {
        self.menu.shown_anchor(&self.laid_out_anchors)
    }

    #[must_use]
    pub fn shown_widget_liveness(&self, kind: PopupKind) -> WidgetLiveness {
        match kind {
            PopupKind::Tooltip => self.tooltip.shown_widget_liveness(&self.laid_out_anchors),
            PopupKind::Menu => self.menu.shown_widget_liveness(&self.laid_out_anchors),
        }
    }

    pub fn leave_after_delay(&mut self, now: Instant, pointer_delay: Duration) -> [HideDue; 2] {
        [
            HideDue {
                kind: PopupKind::Tooltip,
                due: self.tooltip.leave_after_delay(now, pointer_delay),
            },
            HideDue {
                kind: PopupKind::Menu,
                due: self.menu.leave_after_delay(now, pointer_delay),
            },
        ]
    }

    pub fn dismiss_tooltip(&mut self, departing: Departure<ShownHoverCard>) {
        self.tooltip.dismiss(departing);
    }

    pub fn dismiss_menu(&mut self, departing: Departure<()>) {
        self.menu.dismiss(departing);
    }

    fn exit(
        &mut self,
        target: &HoverTarget,
        now: Instant,
        pointer_delay: Duration,
    ) -> Option<HideDue> {
        if let Some(due) = self.menu.exit(target, now, pointer_delay) {
            return Some(HideDue {
                kind: PopupKind::Menu,
                due,
            });
        }
        self.tooltip
            .exit(target, now, pointer_delay)
            .map(|due| HideDue {
                kind: PopupKind::Tooltip,
                due,
            })
    }

    pub fn settle_morph(&mut self, kind: PopupKind) {
        match kind {
            PopupKind::Tooltip => self.tooltip.transition.finish_hiding(),
            PopupKind::Menu => self.menu.transition.finish_hiding(),
        }
    }

    pub fn reconcile_with_panels(
        &mut self,
        panel_surfaces: &BTreeMap<String, Id>,
    ) -> Task<SurfaceRequest> {
        self.tooltip.reconcile_with_panels(panel_surfaces);
        self.menu.reconcile_with_panels(panel_surfaces);
        self.reconcile_keyboard_grab(panel_surfaces)
    }

    fn reconcile_keyboard_grab(
        &mut self,
        panel_surfaces: &BTreeMap<String, Id>,
    ) -> Task<SurfaceRequest> {
        let held_menu_output = self
            .menu
            .transition
            .current()
            .filter(|current| current.retention == CardRetention::UntilDismissed)
            .map(|current| current.placement.output.as_str());
        let grabbing_output = match &self.menu_hints {
            MenuHints::Shown { output } => Some(output.as_str()),
            MenuHints::Hidden => held_menu_output,
        };
        let wanted_grab = grabbing_output
            .and_then(|output| panel_surfaces.get(output).copied())
            .map_or(KeyboardGrab::Released, KeyboardGrab::Held);
        if wanted_grab == self.keyboard_grab {
            return Task::none();
        }
        let released = match self.keyboard_grab {
            KeyboardGrab::Held(surface)
                if panel_surfaces.values().any(|panel| *panel == surface) =>
            {
                Some(Task::done(SurfaceRequest::KeyboardInteractivity {
                    surface,
                    interactivity: KeyboardInteractivity::None,
                }))
            }
            KeyboardGrab::Held(_) | KeyboardGrab::Released => None,
        };
        let grabbed = match wanted_grab {
            KeyboardGrab::Held(surface) => {
                Some(Task::done(SurfaceRequest::KeyboardInteractivity {
                    surface,
                    interactivity: KeyboardInteractivity::Exclusive,
                }))
            }
            KeyboardGrab::Released => None,
        };
        self.keyboard_grab = wanted_grab;
        Task::batch(released.into_iter().chain(grabbed))
    }

    pub fn forget_toast_cards(&mut self, output: &str) {
        self.toast_cards_by_output.remove(output);
    }

    pub fn forget_output(&mut self, output: &str) {
        self.laid_out_anchors.forget_output(output);
        self.forget_toast_cards(output);
        self.tooltip.forget_output(output);
        self.menu.forget_output(output);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HoverCardPresence {
    OnThisOutput,
    Elsewhere,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HoverEffect {
    SwitchesMenu,
    KeepsMenu,
}
