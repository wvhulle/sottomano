use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::theming::text_color;
use iced::Subscription;
use sottomano_panel_nodes::group_indicators::node_tree::{
    BusLink, ChildEvent, DrawPlacement, GroupHeadline, GroupNode, GroupState, HeadlineValue,
    IndicatorNode, KeyedChildEvent, KeyedGroupMessage, ListedIndicator, Liveness, NodeAction,
    NodeGestures, NodeStateMessage, group_state_changed, panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    indicator_group_key::IndicatorGroupFamily,
    indicator_keys::llama_server_indicators::{LlamaServerFact, LlamaServerKey},
    menu_handles::menu_group_keys::ServicesGroupKey,
};
use sottomano_system_readings::{
    ai_usage_spend::llama_server_slots::LlamaServerUnit,
    system_protocol_clients::dbus_desktop_buses::{SessionBus, SystemBus},
    systemd_units_journal::ScopedSystemdUnit,
};
use sottomano_toml_config::Config;

use self::{
    context_fill::ContextFill,
    generation_rate::GenerationRate,
    loaded_model::LoadedModel,
    server_readings::{LlamaServerReadings, ModelCardDelivery, ServerDelivery},
    server_switch::ServerSwitch,
    slot_occupancy::SlotOccupancy,
};
use crate::services_menu::{
    ServicesMenu,
    discovered_systemd_services::{DiscoveredSystemdServices, ScopedServiceCommands},
    menu_routing::ServicesMenuMessage,
};

mod context_fill;
mod generation_rate;
mod gguf_model_card_section;
mod loaded_model;
mod server_readings;
mod server_switch;
mod slot_occupancy;

#[derive(Debug, Clone, Copy)]
pub struct ServerSwitchPressed;

#[derive(Debug, Clone)]
pub enum LlamaServerMessage {
    Services(ScopedServiceCommands),
    Server(ScopedSystemdUnit, ServerDelivery),
    ModelCard(ModelCardDelivery),
    Indicator(KeyedChildEvent<LlamaServerKey, ServerSwitchPressed>),
    State(NodeStateMessage),
}

pub struct LlamaServerGroup {
    pub services: DiscoveredSystemdServices,
    pub readings: LlamaServerReadings,
    pub session_bus: BusLink<SessionBus>,
    pub system_bus: BusLink<SystemBus>,
    pub indicators: BTreeMap<LlamaServerKey, Box<dyn IndicatorNode<LlamaServerGroup>>>,
    pub state: GroupState,
}

impl Default for LlamaServerGroup {
    fn default() -> Self {
        Self {
            services: DiscoveredSystemdServices::default(),
            readings: LlamaServerReadings::default(),
            session_bus: BusLink::Connecting,
            system_bus: BusLink::Connecting,
            indicators: BTreeMap::new(),
            state: GroupState::default(),
        }
    }
}

impl From<KeyedChildEvent<LlamaServerKey, ServerSwitchPressed>> for LlamaServerMessage {
    fn from(event: KeyedChildEvent<LlamaServerKey, ServerSwitchPressed>) -> Self {
        LlamaServerMessage::Indicator(event)
    }
}

impl From<NodeStateMessage> for LlamaServerMessage {
    fn from(message: NodeStateMessage) -> Self {
        LlamaServerMessage::State(message)
    }
}

impl Index<LlamaServerKey> for LlamaServerGroup {
    type Output = dyn IndicatorNode<LlamaServerGroup>;

    fn index(&self, key: LlamaServerKey) -> &Self::Output {
        self.indicators[&key].as_ref()
    }
}

impl PanelNode for LlamaServerGroup {
    type ChildKey = LlamaServerKey;
    type Child = dyn IndicatorNode<LlamaServerGroup>;
    type ChildMessage = ServerSwitchPressed;
    type ChildInput<'parent> = &'parent LlamaServerReadings;
    type Message = LlamaServerMessage;

    fn child_keys(&self) -> impl Iterator<Item = LlamaServerKey> {
        self.indicators.keys().cloned()
    }
}

impl Display for LlamaServerGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::LlamaServer.title())
    }
}

impl LlamaServerGroup {
    fn reconcile_indicators(&mut self, group_key: ServicesGroupKey) {
        let discovered_units: BTreeSet<_> = self.readings.servers.keys().cloned().collect();
        self.indicators
            .retain(|key, _entry| discovered_units.contains(&key.unit));
        discovered_units.into_iter().for_each(|unit| {
            let key = |fact| LlamaServerKey {
                unit: unit.clone(),
                fact,
            };
            let loaded_model = key(LlamaServerFact::LoadedModel);
            let generation_rate = key(LlamaServerFact::GenerationRate);
            let busy_slots = key(LlamaServerFact::BusySlots);
            let context_fill = key(LlamaServerFact::ContextFill);
            let server_switch = key(LlamaServerFact::ServerSwitch);
            let nodes = &mut self.indicators;
            let loaded_model_node = LoadedModel::from(&loaded_model);
            Self::renew_indicator(
                nodes,
                (loaded_model, Box::new(loaded_model_node)),
                &group_key,
                &self.state,
            );
            let generation_rate_node = GenerationRate::from(&generation_rate);
            Self::renew_indicator(
                nodes,
                (generation_rate, Box::new(generation_rate_node)),
                &group_key,
                &self.state,
            );
            let busy_slots_node = SlotOccupancy::from(&busy_slots);
            Self::renew_indicator(
                nodes,
                (busy_slots, Box::new(busy_slots_node)),
                &group_key,
                &self.state,
            );
            let context_fill_node = ContextFill::from(&context_fill);
            Self::renew_indicator(
                nodes,
                (context_fill, Box::new(context_fill_node)),
                &group_key,
                &self.state,
            );
            let server_switch_node = ServerSwitch::from(&server_switch);
            Self::renew_indicator(
                nodes,
                (server_switch, Box::new(server_switch_node)),
                &group_key,
                &self.state,
            );
        });
    }
}

impl GroupNode for LlamaServerGroup {
    type Parent = ServicesMenu;

    fn discovered_indicators() -> Vec<ListedIndicator> {
        vec![
            ListedIndicator::discovered(
                ServerSwitch::discovered_glyph(),
                "Each server",
                ServerSwitch::listed_sections(),
            )
            .pressed(&ServerSwitch::listed_presses()),
            ListedIndicator::discovered(
                LoadedModel::discovered_glyph(),
                "Loaded model",
                LoadedModel::listed_sections(),
            ),
            ListedIndicator::discovered(
                GenerationRate::discovered_glyph(),
                "Generation rate",
                GenerationRate::listed_sections(),
            ),
            ListedIndicator::discovered(
                SlotOccupancy::discovered_glyph(),
                "Busy slots",
                SlotOccupancy::listed_sections(),
            ),
            ListedIndicator::discovered(
                ContextFill::discovered_glyph(),
                "Context fill",
                ContextFill::listed_sections(),
            ),
        ]
    }

    fn group_state(&self) -> &GroupState {
        &self.state
    }

    fn child_input(&self, (): ()) -> &LlamaServerReadings {
        &self.readings
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::Robot(Weight::Regular).into()
    }

    fn headline<'node>(
        &'node self,
        _input: (),
        config: &'node Config,
        _clock: Clock,
        _placement: DrawPlacement,
    ) -> GroupHeadline<'node, Self::Message> {
        GroupHeadline {
            title: self.to_string(),
            icon: self
                .node_glyph()
                .view(config.theme.font.icon_size_px, text_color),
            value: HeadlineValue::Absent,
            gestures: NodeGestures::default(),
        }
    }

    fn update(
        &mut self,
        group_key: &ServicesGroupKey,
        message: LlamaServerMessage,
        _input: (),
        config: &Config,
        clock: Clock,
    ) -> NodeAction<LlamaServerMessage> {
        match message {
            LlamaServerMessage::Services(scoped_commands) => {
                self.services.receive(scoped_commands, clock);
                self.readings.adopt_discovered(
                    self.services.discovered(LlamaServerUnit::discovered),
                    &self.session_bus,
                    &self.system_bus,
                );
                self.reconcile_indicators(*group_key);
                NodeAction::None
            }
            LlamaServerMessage::Server(unit, delivery) => {
                let Some(reading) = self.readings.servers.get_mut(&unit) else {
                    return NodeAction::None;
                };
                match delivery {
                    ServerDelivery::Server(delivery) => {
                        reading.server.receive(delivery, clock);
                        NodeAction::None
                    }
                    ServerDelivery::Switch(message) => reading
                        .switch
                        .update(message, clock)
                        .map(move |message| {
                            LlamaServerMessage::Server(
                                unit.clone(),
                                ServerDelivery::Switch(message),
                            )
                        })
                        .into(),
                }
            }
            LlamaServerMessage::ModelCard(delivery) => {
                self.readings.model_cards.receive(delivery, clock);
                NodeAction::None
            }
            LlamaServerMessage::Indicator(KeyedChildEvent {
                key,
                event: ChildEvent::Node(ServerSwitchPressed),
            }) => {
                let Some(reading) = self.readings.servers.get_mut(&key.unit) else {
                    return NodeAction::None;
                };
                reading
                    .switch
                    .press()
                    .map(move |message| {
                        LlamaServerMessage::Server(
                            key.unit.clone(),
                            ServerDelivery::Switch(message),
                        )
                    })
                    .into()
            }
            LlamaServerMessage::Indicator(KeyedChildEvent { key, event }) => {
                Self::update_indicator(
                    &mut self.indicators,
                    KeyedChildEvent { key, event },
                    &self.readings,
                    group_key,
                    &self.state,
                    config,
                    clock,
                )
            }
            LlamaServerMessage::State(message) => {
                self.session_bus.adopt(&message);
                self.system_bus.adopt(&message);
                self.readings
                    .servers
                    .values_mut()
                    .for_each(|reading| reading.switch.adopt_buses(&message));
                group_state_changed(&mut self.indicators, message, group_key, &mut self.state)
            }
        }
    }

    fn subscription(&self, _input: (), _config: &Config) -> Subscription<LlamaServerMessage> {
        let indicators_liveness = self.liveness_among(self.child_keys(), &self.state);
        if self.state.liveness() == Liveness::Closed && indicators_liveness == Liveness::Closed {
            return Subscription::none();
        }
        let servers = self.readings.servers.iter().map(|(unit, reading)| {
            reading
                .subscription(&self.session_bus, &self.system_bus)
                .with(unit.clone())
                .map(|(unit, delivery)| LlamaServerMessage::Server(unit, delivery))
        });
        let model_cards = self
            .readings
            .servers
            .iter()
            .filter(|(unit, _reading)| {
                let loaded_model = LlamaServerKey {
                    unit: (*unit).clone(),
                    fact: LlamaServerFact::LoadedModel,
                };
                self.liveness_among([loaded_model], &self.state) == Liveness::Open
            })
            .map(|(_unit, reading)| {
                self.readings
                    .model_cards
                    .subscription(reading)
                    .map(LlamaServerMessage::ModelCard)
            });
        Subscription::batch(
            [
                DiscoveredSystemdServices::subscription(&self.session_bus, &self.system_bus)
                    .map(LlamaServerMessage::Services),
            ]
            .into_iter()
            .chain(servers)
            .chain(model_cards),
        )
    }
}

impl From<KeyedGroupMessage<ServicesGroupKey, LlamaServerMessage>> for ServicesMenuMessage {
    fn from(keyed: KeyedGroupMessage<ServicesGroupKey, LlamaServerMessage>) -> Self {
        ServicesMenuMessage::LlamaServer(keyed.message)
    }
}

impl TryFrom<ServicesMenuMessage> for LlamaServerMessage {
    type Error = ServicesMenuMessage;

    fn try_from(message: ServicesMenuMessage) -> Result<Self, ServicesMenuMessage> {
        match message {
            ServicesMenuMessage::LlamaServer(message) => Ok(message),
            other => Err(other),
        }
    }
}
