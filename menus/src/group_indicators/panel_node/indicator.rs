use std::{borrow::Cow, rc::Rc};

use corredo::engagement::Engagement;
use iced::{Element, Task, mouse::ScrollDelta};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::{
        MouseGesture, PressAction, hover_card_body::hover_card_source_delivery::AlertWatch,
    },
    shell_theme::status_look::StatusLook,
};
use sottomano_system_readings::SnapshotSource;
use sottomano_toml_config::Config;

use super::{PanelNode, erased_nodes::Presence};
use crate::group_indicators::{
    indicator_alert::IndicatorAlert,
    indicator_controls::IndicatorPinning,
    indicator_drawing::{IdentityOrdinal, IndicatorFace, IndicatorReadout, readout_view},
    snapshot_absence::{AbsenceCause, Staleness},
    subscribed_snapshot::SubscribedSnapshot,
    toggle_control::SwitchPosition,
};

pub(super) const PRESSED_GESTURES: [MouseGesture; 3] = [
    MouseGesture::LeftClick,
    MouseGesture::MiddleClick,
    MouseGesture::RightClick,
];

#[derive(Clone)]
pub enum Press<'model, Interaction> {
    Inert,
    Does {
        does: &'static str,
        interaction: Interaction,
    },
    Switches {
        position: SwitchPosition,
        does: &'static str,
        interaction: Interaction,
    },
    Stops {
        does: &'static str,
        interaction: Interaction,
    },
    Scrolls {
        does: &'static str,
        on_scroll: Rc<dyn Fn(ScrollDelta) -> Interaction + 'model>,
    },
}

pub enum Refresh<Message, Interaction> {
    Unrefreshable,
    Fetch(Task<Message>),
    Interaction(Interaction),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValuePlace {
    PanelItem,
    MenuRow,
    Handle(Engagement),
}

pub enum ValueView<'model, Message> {
    Shown(Element<'model, Message>),
    Whole(Element<'model, Message>),
    Empty,
}

impl<'model, Message: 'model> ValueView<'model, Message> {
    pub fn map<Mapped: 'model>(
        self,
        mapping: impl Fn(Message) -> Mapped + 'model,
    ) -> ValueView<'model, Mapped> {
        match self {
            ValueView::Shown(value) => ValueView::Shown(value.map(mapping)),
            ValueView::Whole(value) => ValueView::Whole(value.map(mapping)),
            ValueView::Empty => ValueView::Empty,
        }
    }
}

pub struct Absence {
    pub status_look: StatusLook,
    pub presence: Presence,
}

pub enum Held<'model, Reading> {
    Current(&'model Reading),
    Stale(&'model Reading),
    Absent(Absence),
}

impl<'model, Reading: SnapshotSource> From<&'model SubscribedSnapshot<Reading>>
    for Held<'model, Reading>
{
    fn from(snapshot: &'model SubscribedSnapshot<Reading>) -> Self {
        match snapshot {
            SubscribedSnapshot::Available {
                snapshot,
                staleness: Staleness::Current,
                ..
            } => Held::Current(snapshot),
            SubscribedSnapshot::Available {
                snapshot,
                staleness: Staleness::StaleAfterFailure(_),
                ..
            } => Held::Stale(snapshot),
            SubscribedSnapshot::Unavailable { cause } => Held::from(cause),
        }
    }
}

impl<'model, Reading: SnapshotSource> From<&'model AbsenceCause<Reading>>
    for Held<'model, Reading>
{
    fn from(cause: &'model AbsenceCause<Reading>) -> Self {
        Held::Absent(Absence {
            status_look: cause.shown_status_look(),
            presence: match cause {
                AbsenceCause::SourceAbsent => Presence::Unlisted,
                AbsenceCause::Awaiting | AbsenceCause::FetchFailed(_) => Presence::Listed,
            },
        })
    }
}

impl<Reading> Held<'_, Reading> {
    #[must_use]
    pub fn unlisted_while_absent(self) -> Self {
        match self {
            Held::Absent(absence) => Held::Absent(Absence {
                presence: Presence::Unlisted,
                ..absence
            }),
            held @ (Held::Current(_) | Held::Stale(_)) => held,
        }
    }
}

pub trait Indicator<'model>: PanelNode<'model> {
    type Reading: 'model;

    fn reading(&self) -> Held<'model, Self::Reading>;

    fn readout(
        &self,
        _reading: &'model Self::Reading,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        IndicatorReadout::default()
    }

    fn alert(
        &self,
        _reading: &'model Self::Reading,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorAlert {
        IndicatorAlert::new(Cow::from(&self.name()), self.status())
    }

    fn pressed(
        &self,
        _reading: &'model Self::Reading,
        _config: &'model Config,
        _gesture: MouseGesture,
    ) -> Press<'model, Self::Interaction> {
        Press::Inert
    }

    fn press_actions(&self) -> Vec<PressAction> {
        Vec::new()
    }

    fn default_watch(&self) -> AlertWatch {
        AlertWatch::Unwatched
    }

    fn listed(&self, _reading: &'model Self::Reading) -> Presence {
        Presence::Listed
    }

    fn pinning(&self, _config: &Config) -> IndicatorPinning {
        IndicatorPinning::Pinnable
    }

    fn ordinal(&self) -> IdentityOrdinal {
        IdentityOrdinal::Unnumbered
    }

    fn refresh(&self, _config: &Config) -> Refresh<Self::Message, Self::Interaction> {
        Refresh::Unrefreshable
    }

    fn value_view(
        &self,
        reading: &'model Self::Reading,
        face: &IndicatorFace,
        config: &'model Config,
        _place: ValuePlace,
        clock: Clock,
    ) -> ValueView<'model, Self::Interaction> {
        match readout_view(config, face, &self.readout(reading, config, clock)) {
            Some(value) => ValueView::Shown(value),
            None => ValueView::Empty,
        }
    }
}
