use corredo::transitions::ExpansionState;
use iced::Subscription;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum GroupSurface {
    Hidden,
    SummaryOnly,
    AllRows,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GroupSourceDemand {
    surface: GroupSurface,
}

impl GroupSourceDemand {
    #[must_use]
    pub const fn on_panel() -> Self {
        Self {
            surface: GroupSurface::SummaryOnly,
        }
    }

    #[must_use]
    pub const fn hidden() -> Self {
        Self {
            surface: GroupSurface::Hidden,
        }
    }

    #[must_use]
    pub const fn all_rows() -> Self {
        Self {
            surface: GroupSurface::AllRows,
        }
    }

    pub(crate) const fn showing(surface: GroupSurface) -> Self {
        Self { surface }
    }

    #[must_use]
    pub fn expanded_when(mut self, expansion_state: ExpansionState) -> Self {
        if expansion_state == ExpansionState::Expanded && self.surface == GroupSurface::SummaryOnly
        {
            self.surface = GroupSurface::AllRows;
        }
        self
    }

    pub fn while_headline_shown<M>(self, subscription: Subscription<M>) -> Subscription<M> {
        match self.surface {
            GroupSurface::SummaryOnly | GroupSurface::AllRows => subscription,
            GroupSurface::Hidden => Subscription::none(),
        }
    }

    pub fn while_indicators_shown<M>(self, subscription: Subscription<M>) -> Subscription<M> {
        match self.surface {
            GroupSurface::AllRows => subscription,
            GroupSurface::SummaryOnly | GroupSurface::Hidden => Subscription::none(),
        }
    }
}
