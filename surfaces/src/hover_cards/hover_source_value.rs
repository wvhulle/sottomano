use std::collections::HashMap;

use iced::{
    Task,
    futures::{StreamExt, stream},
    task::Handle,
};
use sottomano_system_readings::{Source, source_loops::gated_values};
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

impl<S: Source> HoverSourceValue<S>
where
    S: Eq,
{
    pub fn start_hover<Message: Send + 'static>(
        &mut self,
        source: S,
        received: fn(SourceDelivery<S>) -> Message,
        config: &Config,
    ) -> Task<Message> {
        let debug_delay = config.hover_cards.loading.debug_delay;
        let read_source = source.clone();
        let delayed_values = stream::once(async move {
            sleep(debug_delay).await;
            gated_values(read_source)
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

    pub fn receive(&mut self, outcome: SourceDelivery<S>, clock: Clock) {
        if let Some(latest) = self.hovered_latest_mut() {
            latest.receive(outcome, clock);
        }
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
