use std::{collections::BTreeMap, mem::take};

use iced::{
    Rectangle, Task, task,
    time::{Duration, Instant},
    window::Id,
};
use sottomano_toml_config::screen_edges::Position;
use tokio::time::sleep;

use super::{HideSchedule, HoverCardPresence};
use crate::{
    background_runtime::layer_surfaces::PanelEdge,
    hover_cards::{
        HoverCardMessage, HoverTarget, PointerPresence, PopupKind,
        hover_card_transition::{
            CardRetention, Departed, Departure, HoverCardTransition, LeaveIntent, Occupant,
        },
        laid_out_anchors::{LaidOutAnchors, WidgetLiveness},
    },
};

pub struct PendingSwitch {
    pub parent: PanelEdge,
    pub target: HoverTarget,
    _intent_timer: task::Handle,
}

#[derive(Default)]
enum DeferredSwitch {
    #[default]
    Absent,
    Pending(PendingSwitch),
}

pub struct PopupSlot<Snapshot> {
    pub transition: HoverCardTransition<Snapshot>,
    deferred_switch: DeferredSwitch,
    pub hide_schedule: HideSchedule,
    popup_pointing: PointerPresence,
}

impl<Snapshot> Default for PopupSlot<Snapshot> {
    fn default() -> Self {
        Self {
            transition: HoverCardTransition::default(),
            deferred_switch: DeferredSwitch::Absent,
            hide_schedule: HideSchedule::Unscheduled,
            popup_pointing: PointerPresence::NotPointedAt,
        }
    }
}

impl<Snapshot> PopupSlot<Snapshot> {
    pub fn enter_popup(&mut self) {
        self.popup_pointing = PointerPresence::PointedAt;
        self.deferred_switch = DeferredSwitch::Absent;
        self.hide_schedule = HideSchedule::Unscheduled;
        self.transition.cancel_leave();
    }

    pub fn exit_popup(&mut self, now: Instant, pointer_delay: Duration) -> Instant {
        self.popup_pointing = PointerPresence::NotPointedAt;
        self.leave_after_delay(now, pointer_delay)
    }

    pub fn defer_switch(
        &mut self,
        kind: PopupKind,
        parent: &PanelEdge,
        target: &HoverTarget,
        pointer_delay: Duration,
    ) -> Option<Task<HoverCardMessage>> {
        let current = self.transition.current()?;
        if parent.position != Position::Left || &current.target == target {
            return None;
        }
        self.transition.cancel_leave();
        let (intent_elapsed, handle) = Task::future(sleep(pointer_delay))
            .map(move |()| HoverCardMessage::SwitchIntentElapsed(kind))
            .abortable();
        self.deferred_switch = DeferredSwitch::Pending(PendingSwitch {
            parent: parent.clone(),
            target: target.clone(),
            _intent_timer: handle.abort_on_drop(),
        });
        Some(intent_elapsed)
    }

    pub fn take_pending_switch(&mut self, anchors: &LaidOutAnchors) -> Option<PendingSwitch> {
        let DeferredSwitch::Pending(pending) = take(&mut self.deferred_switch) else {
            return None;
        };
        (anchors.anchored_widget_liveness(&pending.parent.output, &pending.target)
            == WidgetLiveness::Alive)
            .then_some(pending)
    }

    pub fn occupy(&mut self, parent: &PanelEdge, target: HoverTarget, retention: CardRetention) {
        self.deferred_switch = DeferredSwitch::Absent;
        self.popup_pointing = PointerPresence::NotPointedAt;
        self.transition.cancel_leave();
        if self
            .transition
            .current()
            .is_some_and(|current| current.target == target)
        {
            return;
        }
        self.transition.show(Occupant {
            target,
            placement: parent.clone(),
            retention,
        });
    }

    pub fn exit(
        &mut self,
        target: &HoverTarget,
        now: Instant,
        pointer_delay: Duration,
    ) -> Option<Instant> {
        if self.transition.shown_retention() == CardRetention::UntilDismissed {
            return None;
        }
        if let DeferredSwitch::Pending(pending) = &self.deferred_switch
            && &pending.target == target
        {
            self.deferred_switch = DeferredSwitch::Absent;
            return Some(self.leave_after_delay(now, pointer_delay));
        }
        if self.popup_pointing == PointerPresence::PointedAt
            || !self
                .transition
                .current()
                .is_some_and(|current| &current.target == target)
        {
            return None;
        }
        Some(self.leave_after_delay(now, pointer_delay))
    }

    pub fn leave_after_delay(&mut self, now: Instant, pointer_delay: Duration) -> Instant {
        self.transition.request_leave();
        let due = now + pointer_delay;
        if self.transition.shown_retention() != CardRetention::UntilDismissed {
            self.hide_schedule = HideSchedule::DueAt(due);
        }
        due
    }

    pub fn leave_elapsed(&mut self, now: Instant, departing: Departure<Snapshot>) {
        if self.transition.leave_intent() == LeaveIntent::Leaving
            && self.hide_schedule.elapsed_by(now)
        {
            self.hide_schedule = HideSchedule::Unscheduled;
            self.popup_pointing = PointerPresence::NotPointedAt;
            self.transition.hide(departing, now);
        }
    }

    pub fn dismiss(&mut self, departing: Departure<Snapshot>, now: Instant) {
        self.popup_pointing = PointerPresence::NotPointedAt;
        if self.transition.current().is_some() {
            self.transition.hide(departing, now);
        }
    }

    #[must_use]
    pub fn departure(
        &self,
        snapshot_of: impl FnOnce(&HoverTarget) -> Option<Snapshot>,
    ) -> Departure<Snapshot> {
        let Some(current) = self.transition.current() else {
            return Departure::Vanishes;
        };
        let Some(snapshot) = snapshot_of(&current.target) else {
            return Departure::Vanishes;
        };
        Departure::FadesOut(Departed {
            snapshot,
            target: current.target.clone(),
            placement: current.placement.clone(),
        })
    }

    #[must_use]
    pub fn target(&self) -> Option<&HoverTarget> {
        self.transition.current().map(|current| &current.target)
    }

    #[must_use]
    pub fn presence_on(&self, output: &str) -> HoverCardPresence {
        if self
            .transition
            .placement()
            .is_some_and(|placement| placement.output == output)
        {
            HoverCardPresence::OnThisOutput
        } else {
            HoverCardPresence::Elsewhere
        }
    }

    #[must_use]
    pub fn shows_target_on(&self, output: &str, target: &HoverTarget) -> bool {
        self.transition
            .shown_target_on_output()
            .is_some_and(|shown| shown.output == output && shown.target == target)
    }

    #[must_use]
    pub fn shown_anchor(&self, anchors: &LaidOutAnchors) -> Option<Rectangle> {
        let shown = self.transition.shown_target_on_output()?;
        anchors.anchor_bounds(shown.output, shown.target)
    }

    #[must_use]
    pub fn shown_widget_liveness(&self, anchors: &LaidOutAnchors) -> WidgetLiveness {
        match self.transition.current() {
            Some(current) => {
                anchors.anchored_widget_liveness(&current.placement.output, &current.target)
            }
            None => WidgetLiveness::Alive,
        }
    }

    pub fn reconcile_with_panels(
        &mut self,
        panel_surfaces: &BTreeMap<String, Id>,
        now: Instant,
        fade: Duration,
    ) {
        let finished_hiding = self
            .transition
            .hiding_since()
            .is_some_and(|since| now >= since + fade);
        let lost_its_panel = self
            .transition
            .placement()
            .is_some_and(|placement| !panel_surfaces.contains_key(&placement.output));
        if finished_hiding || lost_its_panel {
            self.transition.reset();
        }
    }

    pub fn forget_output(&mut self, output: &str) {
        if self
            .transition
            .placement()
            .is_some_and(|placement| placement.output == output)
        {
            self.transition.reset();
        }
    }
}
