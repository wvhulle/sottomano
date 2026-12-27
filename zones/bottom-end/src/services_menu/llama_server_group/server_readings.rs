use std::{borrow::Cow, collections::BTreeMap, mem::take};

use iced::Subscription;
use sottomano_panel_nodes::group_indicators::{
    node_tree::BusLink,
    toggle_control::SwitchPresses,
    unit_switch::{ServiceReadiness, UnitSwitch, UnitSwitchFace, UnitSwitchMessage},
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::latest_source_value::LatestSourceValue,
};
use sottomano_system_readings::{
    Source,
    ai_usage_spend::{
        gguf_header_model_card::{GgufModelCard, GgufModelCardSource},
        llama_server_slots::{
            ChildInstance, LlamaModelProps, LlamaModelPropsSource, LlamaServer, LlamaServerSource,
            LlamaServerUnit, ModelFileArgument,
        },
    },
    system_protocol_clients::dbus_desktop_buses::{ScopeBus, SessionBus, SystemBus},
    systemd_units_journal::{ScopedSystemdUnit, unit_active_state::UnitActivity},
    voice_dictation_input::huggingface_model_card::{
        HuggingFaceModelCard, HuggingFaceModelCardSource,
    },
};

pub const SERVER_SWITCH: UnitSwitchFace = UnitSwitchFace {
    name: Cow::Borrowed("llama-server"),
    icon: Phosphor::PlugsConnected(Weight::Regular),
    presses: SwitchPresses {
        turning_on: "start llama-server; models load on their first request",
        turning_off: "stop llama-server and free the memory its models hold",
    },
};

#[derive(Debug, Clone)]
pub enum ModelCardDelivery {
    ModelProps(Result<LlamaModelProps, <LlamaModelPropsSource as Source>::SourceError>),
    GgufCard(Result<GgufModelCard, <GgufModelCardSource as Source>::SourceError>),
    BaseModelCard(
        Result<HuggingFaceModelCard, <HuggingFaceModelCardSource as Source>::SourceError>,
    ),
}

#[derive(Debug, Clone)]
pub enum ServerDelivery {
    Server(Result<LlamaServer, <LlamaServerSource as Source>::SourceError>),
    Switch(UnitSwitchMessage),
}

#[derive(Default)]
pub struct LoadedModelCards {
    pub model_props: LatestSourceValue<LlamaModelPropsSource>,
    pub gguf_card: LatestSourceValue<GgufModelCardSource>,
    pub base_model_card: LatestSourceValue<HuggingFaceModelCardSource>,
}

impl LoadedModelCards {
    pub fn receive(&mut self, delivery: ModelCardDelivery, clock: Clock) {
        match delivery {
            ModelCardDelivery::ModelProps(delivery) => self.model_props.receive(delivery, clock),
            ModelCardDelivery::GgufCard(delivery) => {
                self.gguf_card.receive(delivery, clock);
                match self
                    .gguf_card
                    .get()
                    .and_then(GgufModelCard::base_model_repository)
                {
                    Some(_) => self.base_model_card.inputs_found(),
                    None => self.base_model_card.inputs_missing(),
                }
            }
            ModelCardDelivery::BaseModelCard(delivery) => {
                self.base_model_card.receive(delivery, clock);
            }
        }
    }

    pub fn subscription(&self, reading: &LlamaServerReading) -> Subscription<ModelCardDelivery> {
        let Some(resident_model) = reading.server.get().and_then(LlamaServer::resident_model)
        else {
            return Subscription::none();
        };
        let props = match &resident_model.instance {
            ChildInstance::Listening(listening) => source_subscription(LlamaModelPropsSource {
                model_instance: listening.clone(),
            })
            .map(ModelCardDelivery::ModelProps),
            ChildInstance::NotListening => Subscription::none(),
        };
        let gguf = match &resident_model.model_file {
            ModelFileArgument::Given(model_file) => source_subscription(GgufModelCardSource {
                model_file: model_file.clone(),
            })
            .map(ModelCardDelivery::GgufCard),
            ModelFileArgument::NotGiven => Subscription::none(),
        };
        let base_model = match self
            .gguf_card
            .get()
            .and_then(GgufModelCard::base_model_repository)
        {
            Some(repository) => source_subscription(HuggingFaceModelCardSource {
                repository: repository.to_owned(),
            })
            .map(ModelCardDelivery::BaseModelCard),
            None => Subscription::none(),
        };
        Subscription::batch([props, gguf, base_model])
    }
}

pub struct LlamaServerReading {
    pub discovered: LlamaServerUnit,
    pub server: LatestSourceValue<LlamaServerSource>,
    pub switch: UnitSwitch,
}

impl LlamaServerReading {
    #[must_use]
    pub fn readiness(&self) -> ServiceReadiness {
        match self.server.get() {
            Some(_) => ServiceReadiness::Serving,
            None => ServiceReadiness::NotYetServing,
        }
    }

    #[must_use]
    pub fn running_server(&self) -> Option<&LlamaServer> {
        match self.switch.activity()? {
            UnitActivity::Running => self.server.get(),
            UnitActivity::Starting | UnitActivity::Stopping | UnitActivity::Stopped => None,
        }
    }

    pub fn subscription(
        &self,
        session_bus: &BusLink<SessionBus>,
        system_bus: &BusLink<SystemBus>,
    ) -> Subscription<ServerDelivery> {
        Subscription::batch([
            self.switch.subscription().map(ServerDelivery::Switch),
            BusLink::<ScopeBus>::serving_scope(self.discovered.unit.scope, session_bus, system_bus)
                .subscription(|scope_bus| {
                    source_subscription(LlamaServerSource {
                        scope_bus,
                        llama_server_unit: self.discovered.clone(),
                    })
                })
                .map(ServerDelivery::Server),
        ])
    }
}

#[derive(Default)]
pub struct LlamaServerReadings {
    pub servers: BTreeMap<ScopedSystemdUnit, LlamaServerReading>,
    pub model_cards: LoadedModelCards,
}

impl LlamaServerReadings {
    pub fn adopt_discovered(
        &mut self,
        discovered_servers: impl Iterator<Item = LlamaServerUnit>,
        session_bus: &BusLink<SessionBus>,
        system_bus: &BusLink<SystemBus>,
    ) {
        let mut previous = take(&mut self.servers);
        self.servers = discovered_servers
            .map(|discovered| {
                let unit = discovered.unit.clone();
                let reading = previous
                    .remove(&unit)
                    .filter(|kept| kept.discovered == discovered)
                    .unwrap_or_else(|| LlamaServerReading {
                        server: LatestSourceValue::default(),
                        switch: UnitSwitch::new(
                            unit.clone(),
                            SERVER_SWITCH,
                            BusLink::<ScopeBus>::serving_scope(unit.scope, session_bus, system_bus),
                        ),
                        discovered,
                    });
                (unit, reading)
            })
            .collect();
    }
}
