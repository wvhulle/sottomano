use std::{collections::HashMap, mem::replace, time::Duration};

use iced::{
    Task,
    futures::{StreamExt, stream},
    task::Handle,
};
use sottomano_system_readings::{DerivedSource, SnapshotFetch, SnapshotSource, SourcePresence};
use sottomano_toml_config::Config;
use tokio::time::sleep;

use crate::{
    background_runtime::clock::Clock,
    hover_cards::hover_card_body::{
        Section, SectionBadge, SectionBody,
        hover_card_source_delivery::{DeliveryStamp, RefreshDeadline, SourceDelivery},
    },
};

#[derive(Debug, Clone)]
pub struct RememberedSnapshot<S: SnapshotSource> {
    remembered_snapshot: S,
    delivery_timing: DeliveryStamp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RefetchSchedule {
    FetchNow,
    FetchAfter(Duration),
}

#[derive(Debug)]
pub enum HoverFetchProgress<S: SnapshotSource> {
    ServingRemembered,
    AwaitingFirstDelivery,
    Absent(S::Error),
    Delivered {
        snapshot: S,
        delivery_timing: DeliveryStamp,
    },
    Failed(S::Error),
}

#[derive(Debug)]
pub enum SnapshotFetchStage<S: SnapshotSource> {
    Idle,
    Fetching {
        inputs: S::StreamInputs,
        fetch_handle: Handle,
        progress: HoverFetchProgress<S>,
    },
}

#[derive(Debug)]
pub struct HoverFetchedSnapshot<S: SnapshotSource> {
    remembered_by_inputs: HashMap<S::StreamInputs, RememberedSnapshot<S>>,
    pub hover_fetch: SnapshotFetchStage<S>,
}

impl<S: SnapshotSource> Default for HoverFetchedSnapshot<S> {
    fn default() -> Self {
        Self {
            remembered_by_inputs: HashMap::new(),
            hover_fetch: SnapshotFetchStage::Idle,
        }
    }
}

impl<S: SnapshotSource> RememberedSnapshot<S> {
    fn refetch_schedule(&self, clock: Clock) -> RefetchSchedule {
        let RefreshDeadline::DueAt { deadline, .. } = self.delivery_timing.refresh_deadline()
        else {
            return RefetchSchedule::FetchNow;
        };
        match deadline.checked_duration_since(clock.instant) {
            Some(remaining) if !remaining.is_zero() => RefetchSchedule::FetchAfter(remaining),
            Some(_) | None => RefetchSchedule::FetchNow,
        }
    }
}

impl<S: SnapshotSource> HoverFetchProgress<S> {
    fn delivered(snapshot_fetch: SnapshotFetch<S>, clock: Clock) -> Self {
        match snapshot_fetch {
            Ok(snapshot) => HoverFetchProgress::Delivered {
                delivery_timing: DeliveryStamp::delivered(snapshot.delivery_cadence(), clock),
                snapshot,
            },
            Err(failure) => {
                let presence: SourcePresence = failure.clone().into();
                match presence {
                    SourcePresence::Absent => HoverFetchProgress::Absent(failure),
                    SourcePresence::Present => HoverFetchProgress::Failed(failure),
                }
            }
        }
    }
}

impl<S: SnapshotSource> HoverFetchedSnapshot<S>
where
    S::StreamInputs: Eq,
{
    pub fn start_hover_fetch<Message: Send + 'static>(
        &mut self,
        inputs: S::StreamInputs,
        delivered: fn(SnapshotFetch<S>) -> Message,
        config: &Config,
        clock: Clock,
    ) -> Task<Message> {
        let schedule = self
            .remembered_by_inputs
            .get(&inputs)
            .map_or(RefetchSchedule::FetchNow, |remembered| {
                remembered.refetch_schedule(clock)
            });
        let fetch_delay = match schedule {
            RefetchSchedule::FetchNow => config.hover_cards.loading.debug_delay,
            RefetchSchedule::FetchAfter(remaining) => remaining,
        };
        let stream_inputs = inputs.clone();
        let delayed = stream::once(async move {
            sleep(fetch_delay).await;
            S::snapshot_stream(stream_inputs)
        })
        .flatten();
        let (task, fetching) = Task::run(delayed, delivered).abortable();
        self.hover_fetch = SnapshotFetchStage::Fetching {
            inputs,
            fetch_handle: fetching.abort_on_drop(),
            progress: match schedule {
                RefetchSchedule::FetchNow => HoverFetchProgress::AwaitingFirstDelivery,
                RefetchSchedule::FetchAfter(_) => HoverFetchProgress::ServingRemembered,
            },
        };
        task
    }

    pub fn stop(&mut self) {
        self.hover_fetch = SnapshotFetchStage::Idle;
    }

    pub fn receive(&mut self, snapshot_fetch: SnapshotFetch<S>, clock: Clock) {
        let SnapshotFetchStage::Fetching {
            inputs,
            fetch_handle,
            ..
        } = replace(&mut self.hover_fetch, SnapshotFetchStage::Idle)
        else {
            return;
        };
        let progress = HoverFetchProgress::delivered(snapshot_fetch, clock);
        match &progress {
            HoverFetchProgress::Delivered {
                snapshot: delivered_snapshot,
                delivery_timing,
            } => {
                self.remembered_by_inputs.insert(
                    inputs.clone(),
                    RememberedSnapshot {
                        remembered_snapshot: delivered_snapshot.clone(),
                        delivery_timing: *delivery_timing,
                    },
                );
            }
            HoverFetchProgress::Absent(_) => {
                self.remembered_by_inputs.remove(&inputs);
            }
            HoverFetchProgress::ServingRemembered
            | HoverFetchProgress::AwaitingFirstDelivery
            | HoverFetchProgress::Failed(_) => {}
        }
        self.hover_fetch = SnapshotFetchStage::Fetching {
            inputs,
            fetch_handle,
            progress,
        };
    }

    pub fn sample(&self) -> Option<&S> {
        let SnapshotFetchStage::Fetching {
            inputs, progress, ..
        } = &self.hover_fetch
        else {
            return None;
        };
        match progress {
            HoverFetchProgress::Delivered {
                snapshot: delivered_snapshot,
                ..
            } => Some(delivered_snapshot),
            HoverFetchProgress::ServingRemembered | HoverFetchProgress::AwaitingFirstDelivery => {
                self.remembered_by_inputs
                    .get(inputs)
                    .map(|remembered| &remembered.remembered_snapshot)
            }
            HoverFetchProgress::Absent(_) | HoverFetchProgress::Failed(_) => None,
        }
    }

    pub fn section(&self, describe: impl Fn(&S) -> SectionBody) -> Section {
        self.named_section(S::NAME, describe)
    }

    pub fn derived_section<Derived: DerivedSource<Base = S>>(
        &self,
        describe: impl Fn(&Derived) -> SectionBody,
    ) -> Section {
        self.named_section(Derived::NAME, |base| describe(&Derived::derive(base)))
    }

    fn named_section(
        &self,
        source_name: &'static str,
        describe: impl Fn(&S) -> SectionBody,
    ) -> Section {
        let SnapshotFetchStage::Fetching {
            inputs, progress, ..
        } = &self.hover_fetch
        else {
            return Section::source_state(source_name, SourceDelivery::Loading, "");
        };
        let remembered = self.remembered_by_inputs.get(inputs);
        let remembered_or_state = |delivery: SourceDelivery, detail: String| match remembered {
            Some(remembered) => Section {
                title: source_name,
                badge: SectionBadge::Delivery(delivery),
                body: describe(&remembered.remembered_snapshot),
            },
            None => Section::source_state(source_name, delivery, detail),
        };
        match progress {
            HoverFetchProgress::Absent(absence) => {
                Section::source_state(source_name, SourceDelivery::Failed, absence.to_string())
            }
            HoverFetchProgress::ServingRemembered => match remembered {
                Some(remembered) => Section {
                    title: source_name,
                    badge: SectionBadge::Delivery(SourceDelivery::Delivered(
                        remembered.delivery_timing,
                    )),
                    body: describe(&remembered.remembered_snapshot),
                },
                None => Section::source_state(source_name, SourceDelivery::Loading, ""),
            },
            HoverFetchProgress::AwaitingFirstDelivery => {
                remembered_or_state(SourceDelivery::Loading, String::new())
            }
            HoverFetchProgress::Delivered {
                snapshot: delivered_snapshot,
                delivery_timing,
            } => Section {
                title: source_name,
                badge: SectionBadge::Delivery(SourceDelivery::Delivered(*delivery_timing)),
                body: describe(delivered_snapshot),
            },
            HoverFetchProgress::Failed(failure) => {
                remembered_or_state(SourceDelivery::Failed, failure.to_string())
            }
        }
    }
}
