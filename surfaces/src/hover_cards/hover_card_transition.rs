use iced::time::Instant;

use crate::{background_runtime::layer_surfaces::PanelEdge, hover_cards::HoverTarget};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CardRetention {
    UntilPointerLeaves,
    UntilDismissed,
    #[default]
    NothingShown,
}

pub struct Occupant {
    pub target: HoverTarget,
    pub placement: PanelEdge,
    pub retention: CardRetention,
}

pub struct Departed<Snapshot> {
    pub target: HoverTarget,
    pub snapshot: Snapshot,
    pub placement: PanelEdge,
}

pub enum Departure<Snapshot> {
    FadesOut(Departed<Snapshot>),
    Vanishes,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ShownTarget {
    Nothing,
    Target(HoverTarget),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LeaveIntent {
    Leaving,
    Staying,
}

enum Stage<Snapshot> {
    Idle,
    Showing {
        current: Occupant,
        leave_intent: LeaveIntent,
    },
    Hiding {
        previous: Departed<Snapshot>,
        since: Instant,
    },
}

pub struct HoverCardTransition<Snapshot> {
    stage: Stage<Snapshot>,
}

pub struct ShownTargetOnOutput<'transition> {
    pub target: &'transition HoverTarget,
    pub output: &'transition str,
}

impl<Snapshot> Default for HoverCardTransition<Snapshot> {
    fn default() -> Self {
        Self { stage: Stage::Idle }
    }
}

impl<Snapshot> HoverCardTransition<Snapshot> {
    pub fn show(&mut self, current: Occupant) {
        self.stage = Stage::Showing {
            current,
            leave_intent: LeaveIntent::Staying,
        };
    }

    pub fn hide(&mut self, departure: Departure<Snapshot>, now: Instant) {
        self.stage = match departure {
            Departure::FadesOut(previous) => Stage::Hiding {
                previous,
                since: now,
            },
            Departure::Vanishes => Stage::Idle,
        };
    }

    pub fn reset(&mut self) {
        self.stage = Stage::Idle;
    }

    #[must_use]
    pub fn shown_target(&self) -> ShownTarget {
        match &self.stage {
            Stage::Showing { current, .. } => ShownTarget::Target(current.target.clone()),
            Stage::Idle | Stage::Hiding { .. } => ShownTarget::Nothing,
        }
    }

    pub fn request_leave(&mut self) {
        if let Stage::Showing {
            current,
            leave_intent,
        } = &mut self.stage
            && current.retention == CardRetention::UntilPointerLeaves
        {
            *leave_intent = LeaveIntent::Leaving;
        }
    }

    #[must_use]
    pub fn shown_retention(&self) -> CardRetention {
        match &self.stage {
            Stage::Showing { current, .. } => current.retention,
            Stage::Idle | Stage::Hiding { .. } => CardRetention::NothingShown,
        }
    }

    pub fn cancel_leave(&mut self) {
        if let Stage::Showing { leave_intent, .. } = &mut self.stage {
            *leave_intent = LeaveIntent::Staying;
        }
    }

    #[must_use]
    pub fn hiding_since(&self) -> Option<Instant> {
        match self.stage {
            Stage::Hiding { since, .. } => Some(since),
            Stage::Idle | Stage::Showing { .. } => None,
        }
    }

    #[must_use]
    pub fn leave_intent(&self) -> LeaveIntent {
        match self.stage {
            Stage::Showing { leave_intent, .. } => leave_intent,
            Stage::Idle | Stage::Hiding { .. } => LeaveIntent::Staying,
        }
    }

    #[must_use]
    pub fn current(&self) -> Option<&Occupant> {
        match &self.stage {
            Stage::Showing { current, .. } => Some(current),
            Stage::Idle | Stage::Hiding { .. } => None,
        }
    }

    #[must_use]
    pub fn previous(&self) -> Option<&Departed<Snapshot>> {
        match &self.stage {
            Stage::Hiding { previous, .. } => Some(previous),
            Stage::Idle | Stage::Showing { .. } => None,
        }
    }

    #[must_use]
    pub fn shown_target_on_output(&self) -> Option<ShownTargetOnOutput<'_>> {
        match &self.stage {
            Stage::Showing { current, .. } => Some(ShownTargetOnOutput {
                target: &current.target,
                output: current.placement.output.as_str(),
            }),
            Stage::Hiding { previous, .. } => Some(ShownTargetOnOutput {
                target: &previous.target,
                output: previous.placement.output.as_str(),
            }),
            Stage::Idle => None,
        }
    }

    #[must_use]
    pub fn placement(&self) -> Option<&PanelEdge> {
        match &self.stage {
            Stage::Showing { current, .. } => Some(&current.placement),
            Stage::Hiding { previous, .. } => Some(&previous.placement),
            Stage::Idle => None,
        }
    }
}
