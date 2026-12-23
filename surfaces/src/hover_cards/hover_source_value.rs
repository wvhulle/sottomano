use std::{collections::HashMap, sync::Arc};

use iced::{
    Task,
    futures::{Stream, StreamExt, TryStreamExt, stream},
    task::Handle,
};
use sottomano_system_readings::{
    PolledSource, ReadOnceSource, Source,
    source_loops::{poll_loop, read_once_loop},
};
use sottomano_toml_config::Config;
use tokio::time::sleep;

use crate::{
    background_runtime::{background_work::SourceDelivery, clock::Clock},
    hover_cards::{
        hover_card_body::{Section, SectionBody},
        latest_source_value::LatestSourceValue,
    },
};

#[derive(Debug)]
pub enum HoverReadStage<Carrier> {
    Idle,
    Reading {
        source: Carrier,
        read_handle: Handle,
    },
}

pub struct HoverSourceValue<S: Source> {
    latest_by_source: HashMap<S, LatestSourceValue<S>>,
    pub hover_read: HoverReadStage<S>,
}

impl<S: Source> Default for HoverSourceValue<S> {
    fn default() -> Self {
        Self {
            latest_by_source: HashMap::new(),
            hover_read: HoverReadStage::Idle,
        }
    }
}

impl<S: PolledSource> HoverSourceValue<S>
where
    S: Eq,
{
    pub fn start_hover_poll<Message: Send + 'static>(
        &mut self,
        source: S,
        received: fn(SourceDelivery<S>) -> Message,
        config: &Config,
    ) -> Task<Message> {
        let read_source = source.clone();
        self.start_hover(source, received, config, move || poll_loop(read_source))
    }

    pub fn receive_polled(&mut self, outcome: SourceDelivery<S>, clock: Clock) {
        if let Some(latest) = self.hovered_latest_mut() {
            latest.receive_polled(outcome, clock);
        }
    }
}

impl<S: ReadOnceSource> HoverSourceValue<S>
where
    S: Eq,
{
    pub fn start_hover_read_once<Message: Send + 'static>(
        &mut self,
        source: S,
        received: fn(SourceDelivery<S>) -> Message,
        config: &Config,
    ) -> Task<Message> {
        let read_source = source.clone();
        self.start_hover(source, received, config, move || {
            read_once_loop(read_source)
        })
    }

    pub fn receive_read_once(&mut self, outcome: SourceDelivery<S>) {
        if let Some(latest) = self.hovered_latest_mut() {
            latest.receive_read_once(outcome);
        }
    }
}

impl<S: Source> HoverSourceValue<S>
where
    S: Eq,
{
    fn start_hover<Message: Send + 'static, Values>(
        &mut self,
        source: S,
        received: fn(SourceDelivery<S>) -> Message,
        config: &Config,
        source_values: impl FnOnce() -> Values + Send + 'static,
    ) -> Task<Message>
    where
        Values: Stream<Item = Result<S::Value, S::SourceError>> + Send + 'static,
    {
        let debug_delay = config.hover_cards.loading.debug_delay;
        let delayed_values = stream::once(async move {
            sleep(debug_delay).await;
            source_values().map_ok(Arc::new)
        })
        .flatten();
        let (task, reading) = Task::run(delayed_values, received).abortable();
        self.latest_by_source.entry(source.clone()).or_default();
        self.hover_read = HoverReadStage::Reading {
            source,
            read_handle: reading.abort_on_drop(),
        };
        task
    }

    pub fn stop(&mut self) {
        self.hover_read = HoverReadStage::Idle;
    }

    fn hovered_latest_mut(&mut self) -> Option<&mut LatestSourceValue<S>> {
        let HoverReadStage::Reading { source, .. } = &self.hover_read else {
            return None;
        };
        self.latest_by_source.get_mut(source)
    }

    fn hovered_latest(&self) -> Option<&LatestSourceValue<S>> {
        let HoverReadStage::Reading { source, .. } = &self.hover_read else {
            return None;
        };
        self.latest_by_source.get(source)
    }

    pub fn sample(&self) -> Option<&S::Value> {
        self.hovered_latest()?.get()
    }

    pub fn section(&self, describe: impl FnOnce(&S::Value) -> SectionBody) -> Section {
        self.titled_section(S::NAME, describe)
    }

    pub fn titled_section(
        &self,
        title: &'static str,
        describe: impl FnOnce(&S::Value) -> SectionBody,
    ) -> Section {
        match self.hovered_latest() {
            Some(latest) => latest.titled_section(title, describe),
            None => LatestSourceValue::<S>::Awaiting.titled_section(title, describe),
        }
    }
}
