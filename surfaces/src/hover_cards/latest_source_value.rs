use std::{mem::take, sync::Arc, time::Duration};

use sottomano_system_readings::{
    PolledSource, PushPolledSource, PushedSource, ReadOnceSource, Source, SourcePresence,
    source_loops::SamplingNeed,
};
use sottomano_toml_config::secrets::StoredSecret;

use crate::{
    background_runtime::{background_work::SourceDelivery, clock::Clock},
    hover_cards::hover_card_body::{Section, SectionBadge, SectionBody},
};

pub enum CommandOutcome<S: Source> {
    Applied { expected_value: Arc<S::Value> },
    Refused { refusal: S::SourceError },
    Reread { reread_outcome: SourceDelivery<S> },
}

#[derive(Default, Debug, Clone)]
pub enum LatestSourceValue<S: Source> {
    #[default]
    Awaiting,
    InputsMissing,
    Absent(S::SourceError),
    Failed(S::SourceError),
    #[non_exhaustive]
    Current {
        value: Arc<S::Value>,
        badge: SectionBadge,
    },
    #[non_exhaustive]
    Stale {
        value: Arc<S::Value>,
        badge: SectionBadge,
        error: S::SourceError,
    },
}

impl<S: PolledSource> LatestSourceValue<S> {
    pub fn receive_polled(&mut self, outcome: SourceDelivery<S>, clock: Clock) {
        *self = take(self).received(outcome, |_| SectionBadge::Poll {
            period: S::POLL_PERIOD,
            received_at: clock.instant,
        });
    }
}

impl<S: PushedSource> LatestSourceValue<S> {
    pub fn receive_pushed(&mut self, outcome: SourceDelivery<S>) {
        *self = take(self).received(outcome, |_| SectionBadge::Push);
    }
}

impl<S: PushedSource> LatestSourceValue<S>
where
    S::Value: Default,
{
    pub fn receive_pushed_change<Outcome>(
        &mut self,
        change: impl FnOnce(&mut S::Value) -> Outcome,
    ) -> Outcome {
        let mut value = match take(self) {
            LatestSourceValue::Current { value, .. } | LatestSourceValue::Stale { value, .. } => {
                value
            }
            LatestSourceValue::Awaiting
            | LatestSourceValue::InputsMissing
            | LatestSourceValue::Absent(_)
            | LatestSourceValue::Failed(_) => Arc::default(),
        };
        let outcome = change(Arc::make_mut(&mut value));
        *self = LatestSourceValue::Current {
            value,
            badge: SectionBadge::Push,
        };
        outcome
    }
}

impl<S: PushPolledSource> LatestSourceValue<S> {
    pub fn receive_push_polled(&mut self, outcome: SourceDelivery<S>, clock: Clock) {
        *self = take(self).received(outcome, |value| match S::sampling_need(value) {
            SamplingNeed::Settled => SectionBadge::Push,
            SamplingNeed::KeepSampling => SectionBadge::PushPoll {
                period: S::poll_period(value),
                received_at: clock.instant,
            },
        });
    }
}

impl<S: ReadOnceSource> LatestSourceValue<S> {
    pub fn receive_read_once(&mut self, outcome: SourceDelivery<S>) {
        *self = take(self).received(outcome, |_| SectionBadge::ReadOnce);
    }
}

struct HeldValue<'held, S> {
    value: &'held S,
    badge: SectionBadge,
}

enum HeldOrMissing<'held, S> {
    Held(HeldValue<'held, S>),
    Missing(Section),
}

impl<S: Source> LatestSourceValue<S> {
    #[must_use]
    pub fn keyed_by_secret(secret: &StoredSecret) -> Self {
        match secret {
            StoredSecret::Present(_) => LatestSourceValue::Awaiting,
            StoredSecret::Absent => LatestSourceValue::InputsMissing,
        }
    }

    pub fn inputs_missing(&mut self) {
        *self = LatestSourceValue::InputsMissing;
    }

    pub fn inputs_found(&mut self) {
        if let LatestSourceValue::InputsMissing = self {
            *self = LatestSourceValue::Awaiting;
        }
    }

    pub fn get(&self) -> Option<&S::Value> {
        match self {
            LatestSourceValue::Current { value, .. } | LatestSourceValue::Stale { value, .. } => {
                Some(value)
            }
            LatestSourceValue::Awaiting
            | LatestSourceValue::InputsMissing
            | LatestSourceValue::Absent(_)
            | LatestSourceValue::Failed(_) => None,
        }
    }

    #[must_use]
    pub fn awaits_first_value(&self) -> bool {
        matches!(
            self,
            LatestSourceValue::Awaiting | LatestSourceValue::Absent(_)
        )
    }

    pub fn failure(&self) -> Option<&S::SourceError> {
        match self {
            LatestSourceValue::Failed(read_failure) => Some(read_failure),
            LatestSourceValue::Awaiting
            | LatestSourceValue::InputsMissing
            | LatestSourceValue::Absent(_)
            | LatestSourceValue::Current { .. }
            | LatestSourceValue::Stale { .. } => None,
        }
    }

    fn received(
        self,
        outcome: SourceDelivery<S>,
        badge_of: impl FnOnce(&S::Value) -> SectionBadge,
    ) -> Self {
        let read_failure = match outcome {
            Ok(value) => {
                return LatestSourceValue::Current {
                    badge: badge_of(&value),
                    value,
                };
            }
            Err(read_failure) => read_failure,
        };
        let presence: SourcePresence = read_failure.clone().into();
        if presence == SourcePresence::Absent {
            return LatestSourceValue::Absent(read_failure);
        }
        match self {
            LatestSourceValue::Current { value, badge }
            | LatestSourceValue::Stale { value, badge, .. } => LatestSourceValue::Stale {
                value,
                badge,
                error: read_failure,
            },
            LatestSourceValue::Awaiting
            | LatestSourceValue::InputsMissing
            | LatestSourceValue::Absent(_)
            | LatestSourceValue::Failed(_) => LatestSourceValue::Failed(read_failure),
        }
    }

    pub fn apply_command(&mut self, command_outcome: CommandOutcome<S>) {
        *self = match (take(self), command_outcome) {
            (
                LatestSourceValue::Current { .. } | LatestSourceValue::Stale { .. },
                CommandOutcome::Applied { expected_value },
            ) => LatestSourceValue::Current {
                value: expected_value,
                badge: SectionBadge::Expected,
            },
            (
                LatestSourceValue::Current { badge, .. } | LatestSourceValue::Stale { badge, .. },
                CommandOutcome::Reread {
                    reread_outcome: Ok(reread_value),
                },
            ) => LatestSourceValue::Current {
                value: reread_value,
                badge,
            },
            (
                LatestSourceValue::Current { .. } | LatestSourceValue::Stale { .. },
                CommandOutcome::Refused { refusal }
                | CommandOutcome::Reread {
                    reread_outcome: Err(refusal),
                },
            ) => LatestSourceValue::Failed(refusal),
            (
                unheld @ (LatestSourceValue::Awaiting
                | LatestSourceValue::InputsMissing
                | LatestSourceValue::Absent(_)
                | LatestSourceValue::Failed(_)),
                _,
            ) => unheld,
        };
    }

    fn held(&self, title: &'static str) -> HeldOrMissing<'_, S::Value> {
        match self {
            LatestSourceValue::Current { value, badge } => HeldOrMissing::Held(HeldValue {
                value,
                badge: *badge,
            }),
            LatestSourceValue::Stale { value, .. } => HeldOrMissing::Held(HeldValue {
                value,
                badge: SectionBadge::Failed,
            }),
            LatestSourceValue::Awaiting => HeldOrMissing::Missing(Section::loading_source(title)),
            LatestSourceValue::InputsMissing => {
                HeldOrMissing::Missing(Section::unread_source(title))
            }
            LatestSourceValue::Absent(read_failure) | LatestSourceValue::Failed(read_failure) => {
                HeldOrMissing::Missing(Section::failed_source(title, read_failure.to_string()))
            }
        }
    }

    pub fn section(&self, describe: impl FnOnce(&S::Value) -> SectionBody) -> Section {
        self.titled_section(S::NAME, describe)
    }

    pub fn titled_section(
        &self,
        title: &'static str,
        describe: impl FnOnce(&S::Value) -> SectionBody,
    ) -> Section {
        match self.held(title) {
            HeldOrMissing::Held(held) => Section::sourced(title, held.badge, describe(held.value)),
            HeldOrMissing::Missing(missing_section) => missing_section,
        }
    }
}

fn badge_strength_rank(badge: SectionBadge) -> u8 {
    match badge {
        SectionBadge::Failed => 0,
        SectionBadge::Loading | SectionBadge::Unread => 1,
        SectionBadge::Expected => 2,
        SectionBadge::ReadOnce => 3,
        SectionBadge::Poll { .. } => 4,
        SectionBadge::PushPoll { .. } => 5,
        SectionBadge::Push => 6,
        SectionBadge::Shell => 7,
    }
}

fn polled_every(badge: SectionBadge) -> Duration {
    match badge {
        SectionBadge::Poll { period, .. } | SectionBadge::PushPoll { period, .. } => period,
        SectionBadge::Failed
        | SectionBadge::Loading
        | SectionBadge::Unread
        | SectionBadge::Expected
        | SectionBadge::ReadOnce
        | SectionBadge::Push
        | SectionBadge::Shell => Duration::ZERO,
    }
}

fn weaker_badge(first: SectionBadge, second: SectionBadge) -> SectionBadge {
    let first_rank = badge_strength_rank(first);
    let second_rank = badge_strength_rank(second);
    if second_rank < first_rank
        || (second_rank == first_rank && polled_every(second) > polled_every(first))
    {
        second
    } else {
        first
    }
}

pub fn combined_section<First: Source, Second: Source>(
    title: &'static str,
    first: &LatestSourceValue<First>,
    second: &LatestSourceValue<Second>,
    describe: impl FnOnce(&First::Value, &Second::Value) -> SectionBody,
) -> Section {
    let first_held = match first.held(title) {
        HeldOrMissing::Held(held) => held,
        HeldOrMissing::Missing(missing_section) => return missing_section,
    };
    let second_held = match second.held(title) {
        HeldOrMissing::Held(held) => held,
        HeldOrMissing::Missing(missing_section) => return missing_section,
    };
    Section::sourced(
        title,
        weaker_badge(first_held.badge, second_held.badge),
        describe(first_held.value, second_held.value),
    )
}
