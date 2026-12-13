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
    background_runtime::clock::Clock,
    hover_cards::{
        hover_card_body::{Section, SectionBody},
        latest_source_value::LatestSourceValue,
    },
};

#[derive(Debug)]
pub enum HoverReadStage<Inputs> {
    Idle,
    Reading { inputs: Inputs, read_handle: Handle },
}

pub struct HoverSourceValue<S: Source> {
    latest_by_inputs: HashMap<S::SourceInputs, LatestSourceValue<S>>,
    pub hover_read: HoverReadStage<S::SourceInputs>,
}

impl<S: Source> Default for HoverSourceValue<S> {
    fn default() -> Self {
        Self {
            latest_by_inputs: HashMap::new(),
            hover_read: HoverReadStage::Idle,
        }
    }
}

impl<S: PolledSource> HoverSourceValue<S>
where
    S::SourceInputs: Eq,
{
    pub fn start_hover_poll<Message: Send + 'static>(
        &mut self,
        inputs: S::SourceInputs,
        received: fn(Result<Arc<S>, S::SourceError>) -> Message,
        config: &Config,
    ) -> Task<Message> {
        let read_inputs = inputs.clone();
        self.start_hover(inputs, received, config, move || {
            poll_loop::<S>(read_inputs)
        })
    }

    pub fn receive_polled(&mut self, outcome: Result<Arc<S>, S::SourceError>, clock: Clock) {
        if let Some(latest) = self.hovered_latest_mut() {
            latest.receive_polled(outcome, clock);
        }
    }
}

impl<S: ReadOnceSource> HoverSourceValue<S>
where
    S::SourceInputs: Eq,
{
    pub fn start_hover_read_once<Message: Send + 'static>(
        &mut self,
        inputs: S::SourceInputs,
        received: fn(Result<Arc<S>, S::SourceError>) -> Message,
        config: &Config,
    ) -> Task<Message> {
        let read_inputs = inputs.clone();
        self.start_hover(inputs, received, config, move || {
            read_once_loop::<S>(read_inputs)
        })
    }

    pub fn receive_read_once(&mut self, outcome: Result<Arc<S>, S::SourceError>) {
        if let Some(latest) = self.hovered_latest_mut() {
            latest.receive_read_once(outcome);
        }
    }
}

impl<S: Source> HoverSourceValue<S>
where
    S::SourceInputs: Eq,
{
    fn start_hover<Message: Send + 'static, Values>(
        &mut self,
        inputs: S::SourceInputs,
        received: fn(Result<Arc<S>, S::SourceError>) -> Message,
        config: &Config,
        source_values: impl FnOnce() -> Values + Send + 'static,
    ) -> Task<Message>
    where
        Values: Stream<Item = Result<S, S::SourceError>> + Send + 'static,
    {
        let debug_delay = config.hover_cards.loading.debug_delay;
        let delayed_values = stream::once(async move {
            sleep(debug_delay).await;
            source_values().map_ok(Arc::new)
        })
        .flatten();
        let (task, reading) = Task::run(delayed_values, received).abortable();
        self.latest_by_inputs.entry(inputs.clone()).or_default();
        self.hover_read = HoverReadStage::Reading {
            inputs,
            read_handle: reading.abort_on_drop(),
        };
        task
    }

    pub fn stop(&mut self) {
        self.hover_read = HoverReadStage::Idle;
    }

    fn hovered_latest_mut(&mut self) -> Option<&mut LatestSourceValue<S>> {
        let HoverReadStage::Reading { inputs, .. } = &self.hover_read else {
            return None;
        };
        self.latest_by_inputs.get_mut(inputs)
    }

    fn hovered_latest(&self) -> Option<&LatestSourceValue<S>> {
        let HoverReadStage::Reading { inputs, .. } = &self.hover_read else {
            return None;
        };
        self.latest_by_inputs.get(inputs)
    }

    pub fn sample(&self) -> Option<&S> {
        self.hovered_latest()?.get()
    }

    pub fn section(&self, describe: impl FnOnce(&S) -> SectionBody) -> Section {
        self.titled_section(S::NAME, describe)
    }

    pub fn titled_section(
        &self,
        title: &'static str,
        describe: impl FnOnce(&S) -> SectionBody,
    ) -> Section {
        match self.hovered_latest() {
            Some(latest) => latest.titled_section(title, describe),
            None => LatestSourceValue::<S>::Awaiting.titled_section(title, describe),
        }
    }
}
