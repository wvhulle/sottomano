use std::{
    collections::BTreeSet,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{
    popovers::{MenuItem, MenuRowLayout},
    theming::text_color,
};
use iced::{Element, Subscription};
use sottomano_panel_nodes::group_indicators::node_tree::{
    BusLink, CardOffer, ChildEvent, ChildNodes, DrawPlacement, GroupHeadline, GroupState,
    HeadlineValue, IndicatorNode, KeyedChildEvent, Liveness, NodeAction, NodeGestures,
    NodeStateMessage, panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupKey, NodeName},
    indicator_keys::llama_server_indicators::{LlamaServerFact, LlamaServerKey},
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
use crate::services_menu::discovered_systemd_services::{
    DiscoveredSystemdServices, ScopedServiceCommands,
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
    pub indicators: ChildNodes<LlamaServerGroup>,
    pub state: GroupState,
}

impl Default for LlamaServerGroup {
    fn default() -> Self {
        Self {
            services: DiscoveredSystemdServices::default(),
            readings: LlamaServerReadings::default(),
            session_bus: BusLink::Connecting,
            system_bus: BusLink::Connecting,
            indicators: ChildNodes::default(),
            state: GroupState::from(IndicatorGroupKey::sole(IndicatorGroupFamily::LlamaServer)),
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
        &self.indicators[key]
    }
}

impl PanelNode for LlamaServerGroup {
    type ChildKey = LlamaServerKey;
    type Child = dyn IndicatorNode<LlamaServerGroup>;
    type ChildMessage = ServerSwitchPressed;
    type ChildInput<'parent> = &'parent LlamaServerReadings;
    type Message = LlamaServerMessage;

    fn child_keys(&self) -> impl Iterator<Item = LlamaServerKey> {
        self.indicators.entries.keys().cloned()
    }
}

impl Display for LlamaServerGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::LlamaServer.title())
    }
}

impl LlamaServerGroup {
    fn reconcile_indicators(&mut self) {
        let discovered_units: BTreeSet<_> = self.readings.servers.keys().cloned().collect();
        self.indicators
            .entries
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
            nodes.renew_quiet(&self.state, loaded_model, loaded_model_node);
            let generation_rate_node = GenerationRate::from(&generation_rate);
            nodes.renew_quiet(&self.state, generation_rate, generation_rate_node);
            let busy_slots_node = SlotOccupancy::from(&busy_slots);
            nodes.renew_quiet(&self.state, busy_slots, busy_slots_node);
            let context_fill_node = ContextFill::from(&context_fill);
            nodes.renew_quiet(&self.state, context_fill, context_fill_node);
            let server_switch_node = ServerSwitch::from(&server_switch);
            nodes.renew_quiet(&self.state, server_switch, server_switch_node);
        });
    }

    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, LlamaServerMessage>> {
        self.indicators
            .menu_rows(&self.readings, &self.state, config, clock, layout)
    }

    #[must_use]
    pub fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
    ) -> Element<'node, LlamaServerMessage> {
        self.indicators.group_view(
            GroupHeadline {
                title: self.to_string(),
                icon: IconGlyph::from(Phosphor::Robot(Weight::Regular))
                    .view(config.theme.font.icon_size_px, text_color),
                value: HeadlineValue::Absent,
                gestures: NodeGestures::default(),
            },
            &self.readings,
            &self.state,
            config,
            clock,
            placement,
        )
    }

    #[must_use]
    pub fn card(&self, row: &NodeName, config: &Config, clock: Clock) -> CardOffer {
        self.indicators
            .named_card(row, &self.readings, config, clock)
    }

    pub fn update(
        &mut self,
        message: LlamaServerMessage,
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
                self.reconcile_indicators();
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
            LlamaServerMessage::Indicator(KeyedChildEvent { key, event }) => self
                .indicators
                .update(key, event, &self.readings, &self.state, config, clock),
            LlamaServerMessage::State(message) => {
                self.session_bus.adopt(&message);
                self.system_bus.adopt(&message);
                self.readings
                    .servers
                    .values_mut()
                    .for_each(|reading| reading.switch.adopt_buses(&message));
                self.indicators.state_changed(message, &mut self.state)
            }
        }
    }

    pub fn subscription(&self) -> Subscription<LlamaServerMessage> {
        let indicators_liveness = self
            .indicators
            .liveness_among(self.child_keys(), &self.state);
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
                self.indicators.liveness(loaded_model, &self.state) == Liveness::Open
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
