use std::sync::mpsc::Sender;

use pipewire::{
    core::CoreRc,
    properties::PropertiesBox,
    registry::{GlobalObject, RegistryRc},
    spa::{param::ParamType, utils::result::AsyncSeq},
};

use crate::{
    Command, DefaultChoice, DeviceFlow, SessionEvents,
    audio_graph::Change,
    level_resolution::write_levels,
    object_listeners::Proxies,
    object_props::{DefaultNodeTarget, GlobalId},
    publish_change,
    spectrum_taps::SpectrumTaps,
};

const DEFAULT_TARGET_VALUE_KIND: &str = "Spa:String:JSON";

fn configured_default_key(flow: DeviceFlow) -> &'static str {
    match flow {
        DeviceFlow::Output => "default.configured.audio.sink",
        DeviceFlow::Input => "default.configured.audio.source",
    }
}

#[derive(Clone, Copy, Default, PartialEq)]
pub(crate) enum GraphEnumeration {
    #[default]
    NotStarted,
    ListingGlobals(AsyncSeq),
    AnsweringBinds(AsyncSeq),
    Settled,
}

impl GraphEnumeration {
    pub(crate) fn started(sync_result: Result<AsyncSeq, pipewire::Error>) -> Self {
        sync_result
            .inspect_err(|sync_error| {
                tracing::warn!(error = %sync_error, "audio: pipewire sync failed");
            })
            .map_or(Self::Settled, Self::ListingGlobals)
    }

    fn advanced(
        self,
        finished: AsyncSeq,
        sync_again: impl FnOnce() -> Result<AsyncSeq, pipewire::Error>,
    ) -> Self {
        match self {
            Self::ListingGlobals(pending) if pending == finished => sync_again()
                .inspect_err(|sync_error| {
                    tracing::warn!(error = %sync_error, "audio: pipewire sync failed");
                })
                .map_or(Self::Settled, Self::AnsweringBinds),
            Self::AnsweringBinds(pending) if pending == finished => Self::Settled,
            unfinished => unfinished,
        }
    }
}

pub(crate) enum LoopMessage {
    GlobalAdded(GlobalObject<PropertiesBox>),
    GlobalRemoved(GlobalId),
    SyncDone(AsyncSeq),
    DeviceParamsChanged(GlobalId),
    Commanded(Command),
    DaemonGone,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LoopFlow {
    Continue,
    Stop,
}

pub(crate) struct PipewireDriver {
    pub(crate) core: CoreRc,
    pub(crate) registry: RegistryRc,
    pub(crate) proxies: Proxies,
    pub(crate) enumeration: GraphEnumeration,
    pub(crate) spectrum_taps: SpectrumTaps,
    pub(crate) events: SessionEvents,
    pub(crate) loop_messages: Sender<LoopMessage>,
}

pub(crate) fn forward(loop_messages: &Sender<LoopMessage>, message: LoopMessage) {
    loop_messages
        .send(message)
        .inspect_err(|_| tracing::debug!("audio: pipewire loop is gone, dropping a message"))
        .ok();
}

impl PipewireDriver {
    pub(crate) fn update(&mut self, message: LoopMessage) -> LoopFlow {
        match message {
            LoopMessage::GlobalAdded(global) => self.track_global(&global),
            LoopMessage::GlobalRemoved(id) => {
                self.proxies.remove(id);
                publish_change(&self.events, Change::ObjectRemoved(id));
            }
            LoopMessage::SyncDone(finished) => {
                let previous = self.enumeration;
                self.enumeration = previous.advanced(finished, || self.core.sync(0));
                if previous != GraphEnumeration::Settled
                    && self.enumeration == GraphEnumeration::Settled
                {
                    publish_change(&self.events, Change::EnumerationSettled);
                }
            }
            LoopMessage::DeviceParamsChanged(id) => {
                if let Some(device) = self.proxies.devices.get(&id) {
                    device
                        .proxy
                        .enum_params(0, Some(ParamType::Route), 0, u32::MAX);
                    device
                        .proxy
                        .enum_params(0, Some(ParamType::EnumRoute), 0, u32::MAX);
                }
            }
            LoopMessage::Commanded(Command::WriteLevels(resolved_change)) => {
                write_levels(&self.proxies, &resolved_change);
            }
            LoopMessage::Commanded(Command::ChooseDefault(default_choice)) => {
                self.choose_default(&default_choice);
            }
            LoopMessage::Commanded(Command::TapSpectra(spectrum_targets)) => {
                self.spectrum_taps.reconcile(spectrum_targets);
            }
            LoopMessage::Commanded(Command::Stop) | LoopMessage::DaemonGone => {
                return LoopFlow::Stop;
            }
        }
        LoopFlow::Continue
    }

    fn choose_default(&self, default_choice: &DefaultChoice) {
        let Some(default_metadata) = self.proxies.defaults.first() else {
            tracing::warn!(
                direction = default_choice.flow.label(),
                "audio: no default metadata takes the chosen default"
            );
            return;
        };
        let target = DefaultNodeTarget {
            name: default_choice.node_name.to_string(),
        };
        match serde_json::to_string(&target) {
            Ok(target_json) => default_metadata.proxy.set_property(
                0,
                configured_default_key(default_choice.flow),
                Some(DEFAULT_TARGET_VALUE_KIND),
                Some(&target_json),
            ),
            Err(error) => {
                tracing::warn!(error = %error, "audio: chosen default is not serializable");
            }
        }
    }
}
