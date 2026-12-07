use std::{collections::BTreeMap, mem::take};

use iced::{
    Alignment, Element, Subscription,
    widget::{Column, Row},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::hover_card_body::hover_card_source_delivery::HoverCard,
    indicator_group_identity::{IndicatorGroupIdentity, NodeName},
};
use sottomano_system_readings::{
    SnapshotFetch,
    ai_usage_spend::llama_server_slots::LlamaServerUnit,
    system_protocol_clients::dbus_desktop_buses::{OnBus, ScopeBus},
    systemd_units_journal::{SystemdUnitScope, service_commands::ServiceCommands},
};
use sottomano_toml_config::Config;

use super::{
    llama_server_instance::{LlamaInstanceMessage, LlamaServerInstance},
    loaded_model::LoadedModelCards,
};
use crate::group_indicators::{
    node_tree::{
        BusLink, GroupSetting, IndicatorState, Liveness, NodeAction, NodePlace, NodeStateMessage,
        PanelNode, PlacedReading, RestoredStates,
    },
    subscribed_snapshot::SubscribedSnapshot,
};

pub struct ScopedLlamaServers {
    pub scope: SystemdUnitScope,
    pub identity: IndicatorGroupIdentity,
    pub services: SubscribedSnapshot<ServiceCommands>,
    pub servers: BTreeMap<String, LlamaServerInstance>,
    pub restored: RestoredStates,
    pub inherited: GroupSetting,
    pub scope_bus: BusLink<ScopeBus>,
}

#[derive(Debug, Clone)]
pub enum ScopedServersMessage {
    Services(SnapshotFetch<ServiceCommands>),
    Instance(String, LlamaInstanceMessage),
    State(NodeStateMessage),
}

impl ScopedLlamaServers {
    #[must_use]
    pub fn new(scope: SystemdUnitScope, identity: IndicatorGroupIdentity) -> Self {
        Self {
            scope_bus: BusLink::Disconnected,
            scope,
            inherited: GroupSetting::default(),
            identity,
            services: SubscribedSnapshot::default(),
            servers: BTreeMap::new(),
            restored: RestoredStates::Unrestored,
        }
    }

    fn adopt_discovered(&mut self) {
        let mut previous = take(&mut self.servers);
        let scope = self.scope;
        let identity = &self.identity;
        let restored = &self.restored;
        let inherited = &self.inherited;
        let scope_bus = &self.scope_bus;
        self.servers = self
            .services
            .get()
            .into_iter()
            .flat_map(|services| services.services.iter())
            .filter_map(|command| LlamaServerUnit::discovered(scope, command))
            .fold(BTreeMap::new(), |mut servers, discovered| {
                let unit_name = discovered.unit.unit_name.clone();
                let instance = previous
                    .remove(&unit_name)
                    .filter(|kept| kept.discovered == discovered)
                    .unwrap_or_else(|| {
                        LlamaServerInstance::new(
                            scope,
                            discovered,
                            identity,
                            restored,
                            inherited.clone(),
                            scope_bus.clone(),
                        )
                    });
                servers.insert(unit_name, instance);
                servers
            });
    }

    pub fn row_liveness(&self) -> impl Iterator<Item = Liveness> + '_ {
        self.servers
            .values()
            .flat_map(LlamaServerInstance::row_liveness)
    }

    pub fn card(
        &self,
        row: &NodeName,
        config: &Config,
        model_cards: &LoadedModelCards,
        clock: Clock,
    ) -> Option<HoverCard> {
        let instance = self
            .servers
            .values()
            .find(|instance| instance.row_names().contains(row))?;
        instance.card(row, config, model_cards, clock)
    }
}

impl ScopedLlamaServers {
    pub fn placed_rows<'node, Placed>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: NodePlace,
        model_cards: &'node LoadedModelCards,
        placed: impl Fn(&IndicatorState, Element<'node, ScopedServersMessage>) -> Placed,
    ) -> Vec<Placed> {
        self.servers
            .iter()
            .flat_map(|(unit_name, instance)| {
                instance.placed_rows(config, clock, place, model_cards, |row_state, element| {
                    let unit_name = unit_name.clone();
                    placed(
                        row_state,
                        element.map(move |message| {
                            ScopedServersMessage::Instance(unit_name.clone(), message)
                        }),
                    )
                })
            })
            .collect()
    }
}

impl PanelNode for ScopedLlamaServers {
    type Message = ScopedServersMessage;
    type Input<'input> = PlacedReading<'input, LoadedModelCards>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        input: PlacedReading<'node, LoadedModelCards>,
    ) -> Element<'node, ScopedServersMessage> {
        let place = input.place;
        let rows = self.servers.iter().flat_map(|(unit_name, instance)| {
            instance
                .placed_rows(
                    config,
                    clock,
                    place,
                    input.reading,
                    |_row_state, element| element,
                )
                .into_iter()
                .map(move |row_element| {
                    let unit_name = unit_name.clone();
                    row_element.map(move |message| {
                        ScopedServersMessage::Instance(unit_name.clone(), message)
                    })
                })
        });
        match place {
            NodePlace::PanelItem => Row::with_children(rows).align_y(Alignment::Center).into(),
            NodePlace::MenuRow(_) | NodePlace::MenuHeader(_) | NodePlace::Handle(_) => {
                Column::with_children(rows).into()
            }
        }
    }

    fn update(
        &mut self,
        message: ScopedServersMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ScopedServersMessage> {
        match message {
            ScopedServersMessage::Services(delivery) => {
                self.services.receive(delivery, clock);
                self.adopt_discovered();
                NodeAction::None
            }
            ScopedServersMessage::Instance(unit_name, message) => {
                let Some(instance) = self.servers.get_mut(&unit_name) else {
                    return NodeAction::None;
                };
                instance
                    .update(message, config, clock)
                    .map(move |message| ScopedServersMessage::Instance(unit_name.clone(), message))
            }
            ScopedServersMessage::State(message) => {
                self.scope_bus.adopt_for_scope(self.scope, &message);

                self.restored.update(&message);
                if let NodeStateMessage::Inherit(setting) = &message {
                    self.inherited = setting.clone();
                }
                NodeAction::Batch(
                    self.servers
                        .iter_mut()
                        .map(|(unit_name, instance)| {
                            let unit_name = unit_name.clone();
                            instance
                                .forward_to_rows(&message, config, clock)
                                .map(move |message| {
                                    ScopedServersMessage::Instance(unit_name.clone(), message)
                                })
                        })
                        .collect(),
                )
            }
        }
    }

    fn subscription(&self, config: &Config) -> Subscription<ScopedServersMessage> {
        Subscription::batch(
            [self
                .scope_bus
                .keyed_snapshot_subscription::<ServiceCommands, SystemdUnitScope>(
                    self.scope,
                    |bus, inputs| OnBus { bus, inputs },
                )
                .map(|(_scope, delivery)| ScopedServersMessage::Services(delivery))]
            .into_iter()
            .chain(self.servers.iter().map(|(unit_name, instance)| {
                instance
                    .subscription(config)
                    .with(unit_name.clone())
                    .map(|(unit_name, message)| ScopedServersMessage::Instance(unit_name, message))
            })),
        )
    }
}
