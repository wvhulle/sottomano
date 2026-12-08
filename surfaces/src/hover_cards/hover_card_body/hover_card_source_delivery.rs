use std::{
    borrow::Cow,
    time::{Duration, Instant},
};

use diesel::{deserialize::FromSqlRow, expression::AsExpression, sql_types::Text};
use sottomano_system_readings::delivery_cadence_drivers::DeliveryCadence;
use sottomano_toml_config::severity::Severity;

use super::Section;
use crate::{
    background_runtime::clock::Clock,
    hover_cards::{HoverTarget, IndicatorKey, MouseGesture, PinnedBreadcrumb, PressAction},
    indicator_group_identity::NodeName,
    menu_handles::menu_pins::GroupMenuPin,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeliveryStamp {
    pub cadence: DeliveryCadence,
    pub delivered_at: Instant,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefreshDeadline {
    DueAt {
        refresh_period: Duration,
        deadline: Instant,
    },
    NeverRefreshes,
}

impl DeliveryStamp {
    #[must_use]
    pub fn delivered(cadence: DeliveryCadence, clock: Clock) -> Self {
        Self {
            cadence,
            delivered_at: clock.instant,
        }
    }

    #[must_use]
    pub fn redelivered(self, clock: Clock) -> Self {
        Self {
            delivered_at: clock.instant,
            ..self
        }
    }

    #[must_use]
    pub fn refresh_deadline(self) -> RefreshDeadline {
        match self.cadence {
            DeliveryCadence::PeriodicPolling(polling)
            | DeliveryCadence::LivePushWithRecheck(polling) => RefreshDeadline::DueAt {
                refresh_period: polling.poll_period,
                deadline: self.delivered_at + polling.poll_period,
            },
            DeliveryCadence::LivePush | DeliveryCadence::SingleRead => {
                RefreshDeadline::NeverRefreshes
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceDelivery {
    Delivered(DeliveryStamp),
    Loading,
    Failed,
}

#[derive(Debug, Clone)]
pub struct HoverCard {
    pub sections: Vec<Section>,
    pub gestures: Vec<PressAction>,
    pub alerts: Vec<AlertLine>,
}

#[derive(Debug, Clone)]
pub enum ShownHoverCard {
    Floating(HoverCard),
    Pinned {
        breadcrumb: PinnedBreadcrumb,
        card: HoverCard,
    },
}

impl HoverCard {
    pub fn new(
        sections: impl IntoIterator<Item = Section>,
        mut gestures: Vec<PressAction>,
        alerts: Vec<AlertLine>,
    ) -> Self {
        gestures.sort_by_key(|gesture| gesture.gesture);
        Self {
            sections: sections.into_iter().collect(),
            gestures,
            alerts,
        }
    }

    #[must_use]
    pub fn shown_for(
        self,
        target: &HoverTarget,
        card_key: &IndicatorKey,
        alerts: Vec<AlertLine>,
    ) -> ShownHoverCard {
        let HoverTarget::PinnedOnPanel(panel_pin) = target else {
            return ShownHoverCard::Floating(Self { alerts, ..self });
        };
        let breadcrumb = PinnedBreadcrumb {
            group_title: NodeName::fixed(card_key.group.family.title()),
            pin: panel_pin.clone(),
        };
        let expands_group = matches!(panel_pin.entry, GroupMenuPin::Group(_))
            && self
                .gestures
                .iter()
                .all(|press_action| press_action.gesture != MouseGesture::LeftClick);
        let mut gestures = self.gestures;
        if expands_group {
            gestures.push(PressAction {
                gesture: MouseGesture::LeftClick,
                does: Cow::Borrowed("expand or collapse the group"),
            });
        }
        ShownHoverCard::Pinned {
            breadcrumb,
            card: Self::new(self.sections, gestures, alerts),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, AsExpression, FromSqlRow)]
#[diesel(sql_type = Text)]
pub enum AlertWatch {
    Watched,
    Unwatched,
}

impl AlertWatch {
    #[must_use]
    pub const fn toggled(self) -> Self {
        match self {
            AlertWatch::Watched => AlertWatch::Unwatched,
            AlertWatch::Unwatched => AlertWatch::Watched,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LimitLine {
    pub severity: Severity,
    pub condition: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AlertLine {
    pub title: String,
    pub limits: Vec<LimitLine>,
    pub watch: AlertWatch,
    pub indicator: IndicatorKey,
}
