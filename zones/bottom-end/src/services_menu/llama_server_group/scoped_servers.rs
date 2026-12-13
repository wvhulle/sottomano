use std::{collections::BTreeMap, mem::take, sync::Arc};

use iced::{
    Alignment, Element, Subscription,
    widget::{Column, Row},
};
use sottomano_panel_nodes::group_indicators::node_tree::{
    BusLink, DrawPlacement, GroupState, IndicatorState, Liveness, NodeAction, NodeStateMessage,
    PanelNode, RestoredStates,
};
use sottomano_surfaces::{
    background_runtime::{background_work::pushed_subscription, clock::Clock},
    hover_cards::{
        hover_card_body::shown_hover_card::HoverCard, latest_source_value::LatestSourceValue,
    },
    indicator_group_identity::{IndicatorGroupIdentity, NodeName},
};
use sottomano_system_readings::{
    Source,
    ai_usage_spend::llama_server_slots::LlamaServerUnit,
    system_protocol_clients::dbus_desktop_buses::{OnBus, ScopeBus},
    systemd_units_journal::{SystemdUnitScope, service_commands::ServiceCommands},
};
use sottomano_toml_config::Config;

use super::{
    llama_server_instance::{LlamaInstanceMessage, LlamaServerInstance},
    loaded_model::LoadedModelCards,
};

pub struct ScopedLlamaServers {
    pub scope: SystemdUnitScope,
    pub identity: IndicatorGroupIdentity,
    pub services: LatestSourceValue<ServiceCommands>,
    pub servers: BTreeMap<String, LlamaServerInstance>,
    pub restored: RestoredStates,
    pub scope_bus: BusLink<ScopeBus>,
}

#[derive(Debug, Clone)]
pub enum ScopedServersMessage {
    Services(Result<Arc<ServiceCommands>, <ServiceCommands as Source>::SourceError>),
    Instance(String, LlamaInstanceMessage),
    State(NodeStateMessage),
}

impl ScopedLlamaServers {
    #[must_use]
    pub fn new(scope: SystemdUnitScope, identity: IndicatorGroupIdentity) -> Self {
        Self {
            scope_bus: BusLink::Disconnected,
            scope,
            identity,
            services: LatestSourceValue::default(),
            servers: BTreeMap::new(),
            restored: RestoredStates::Unrestored,
        }
    }

    fn adopt_discovered(&mut self) {
        let mut previous = take(&mut self.servers);
        let scope = self.scope;
        let identity = &self.identity;
        let restored = &self.restored;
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
                            scope_bus.clone(),
                        )
                    });
                servers.insert(unit_name, instance);
                servers
            });
    }

    pub fn row_liveness<'node>(
        &'node self,
        group_state: &'node GroupState,
    ) -> impl Iterator<Item = Liveness> + 'node {
        self.servers
            .values()
            .flat_map(move |instance| instance.row_liveness(group_state))
    }

    pub fn card(
        &self,
        row: &NodeName,
        config: &Config,
        model_cards: &LoadedModelCards,
        clock: Clock,

        parent_state: &GroupState,
    ) -> Option<HoverCard> {
        let instance = self
            .servers
            .values()
            .find(|instance| instance.row_names().contains(row))?;
        instance.card(row, config, model_cards, clock, parent_state)
    }
}

impl ScopedLlamaServers {
    pub fn placed_rows<'node, Placed>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: DrawPlacement,
        model_cards: &'node LoadedModelCards,
        placed: impl Fn(&IndicatorState, Element<'node, ScopedServersMessage>) -> Placed,

        parent_state: &'node GroupState,
    ) -> Vec<Placed> {
        self.servers
            .iter()
            .flat_map(|(unit_name, instance)| {
                instance.placed_rows(
                    config,
                    clock,
                    place,
                    model_cards,
                    |row_state, element| {
                        let unit_name = unit_name.clone();
                        placed(
                            row_state,
                            element.map(move |message| {
                                ScopedServersMessage::Instance(unit_name.clone(), message)
                            }),
                        )
                    },
                    parent_state,
                )
            })
            .collect()
    }
}

impl PanelNode for ScopedLlamaServers {
    type Message = ScopedServersMessage;
    type FromParent<'parent> = &'parent LoadedModelCards;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, ScopedServersMessage> {
        let place = placement;
        let rows = self.servers.iter().flat_map(|(unit_name, instance)| {
            instance
                .placed_rows(
                    config,
                    clock,
                    place,
                    from_parent,
                    |_row_state, element| element,
                    parent_state,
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
            DrawPlacement::PanelItem => Row::with_children(rows).align_y(Alignment::Center).into(),
            DrawPlacement::MenuRow(_) | DrawPlacement::MenuHeader(_) | DrawPlacement::Handle(_) => {
                Column::with_children(rows).into()
            }
        }
    }

    fn update(
        &mut self,
        message: ScopedServersMessage,
        config: &Config,
        clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<ScopedServersMessage> {
        match message {
            ScopedServersMessage::Services(delivery) => {
                self.services.receive_pushed(delivery);
                self.adopt_discovered();
                NodeAction::None
            }
            ScopedServersMessage::Instance(unit_name, message) => {
                let Some(instance) = self.servers.get_mut(&unit_name) else {
                    return NodeAction::None;
                };
                instance
                    .update(message, config, clock, parent_state)
                    .map(move |message| ScopedServersMessage::Instance(unit_name.clone(), message))
            }
            ScopedServersMessage::State(message) => {
                self.scope_bus.adopt_for_scope(self.scope, &message);

                self.restored.update(&message);
                NodeAction::Batch(
                    self.servers
                        .iter_mut()
                        .map(|(unit_name, instance)| {
                            let unit_name = unit_name.clone();
                            instance
                                .forward_to_rows(&message, config, clock, parent_state)
                                .map(move |message| {
                                    ScopedServersMessage::Instance(unit_name.clone(), message)
                                })
                        })
                        .collect(),
                )
            }
        }
    }

    fn subscription(
        &self,
        config: &Config,
        parent_state: Self::ParentState<'_>,
    ) -> Subscription<ScopedServersMessage> {
        Subscription::batch(
            [self
                .scope_bus
                .subscription(|bus| {
                    let subscription_key = self.scope;
                    let inputs = subscription_key;
                    pushed_subscription::<ServiceCommands>(OnBus { bus, inputs })
                        .with(subscription_key)
                })
                .map(|(_scope, delivery)| ScopedServersMessage::Services(delivery))]
            .into_iter()
            .chain(self.servers.iter().map(|(unit_name, instance)| {
                instance
                    .subscription(config, parent_state)
                    .with(unit_name.clone())
                    .map(|(unit_name, message)| ScopedServersMessage::Instance(unit_name, message))
            })),
        )
    }
}
