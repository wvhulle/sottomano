use sottomano_panel_nodes::group_indicators::node_tree::BusLink;
use sottomano_surfaces::background_runtime::background_work::source_subscription;
use sottomano_system_readings::{
    Source, home_assistant_entities::LabelledHomeSource,
    system_protocol_clients::dbus_desktop_buses::SystemBus,
};
mod area_group;
mod entity_glyphs;
mod entity_level_slider;
mod entity_presses;
mod entity_row;
mod home_group_view;
mod server_setup_card;

use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use iced::Subscription;
use sottomano_panel_nodes::group_indicators::{
    node_tree::{
        CardOffer, ChildEvent, GroupState, KeyedChildEvent, Liveness, NodeAction, NodeStateMessage,
        RestoredStates, panel_node::PanelNode,
    },
    slider_control::ControlMessage,
};
use sottomano_surfaces::{
    background_runtime::{background_work::logged_failure_task, clock::Clock},
    hover_cards::{IndicatorKey, latest_source_value::LatestSourceValue},
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupKey, NodeName},
};
use sottomano_system_commands::home_assistant_services::{EntityServiceCall, call_entity_service};
use sottomano_system_readings::home_assistant_entities::{
    AreaPlacement, HomeAssistantLogin, LabelledHome,
};
use sottomano_toml_config::{Config, secrets::StoredSecret};

use self::{
    area_group::{AreaGroup, AreaInput, AreaMessage},
    entity_row::EntityRowMessage,
    server_setup_card::SetupGap,
};

pub struct HomeAssistantGroup {
    pub access_token: StoredSecret,
    pub home: LatestSourceValue<LabelledHomeSource>,
    pub area_groups: BTreeMap<AreaPlacement, AreaGroup>,
    pub restored: RestoredStates,
    pub state: GroupState,
    pub system_bus: BusLink<SystemBus>,
}

#[derive(Debug, Clone)]
pub enum HomeAssistantMessage {
    Home(Result<LabelledHome, <LabelledHomeSource as Source>::SourceError>),
    Area(AreaPlacement, AreaMessage),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for HomeAssistantMessage {
    fn from(message: NodeStateMessage) -> Self {
        HomeAssistantMessage::State(message)
    }
}

impl HomeAssistantGroup {
    #[must_use]
    pub fn new(access_token: StoredSecret) -> Self {
        Self {
            home: LatestSourceValue::keyed_by_secret(&access_token),
            access_token,
            area_groups: BTreeMap::new(),
            restored: RestoredStates::default(),
            system_bus: BusLink::default(),
            state: GroupState::from(IndicatorGroupKey::sole(IndicatorGroupFamily::HomeAssistant)),
        }
    }

    pub fn login(&self, config: &Config) -> Result<HomeAssistantLogin, Vec<SetupGap>> {
        let server_config = &config.panel_menus.home.home_assistant;
        let server_url = server_config.configured_server_url();
        let setup_gaps: Vec<SetupGap> = [
            server_url.is_none().then_some(SetupGap::ServerUrlUnset),
            (self.access_token == StoredSecret::Absent).then_some(SetupGap::AccessTokenMissing),
        ]
        .into_iter()
        .flatten()
        .collect();
        let Some(server_url) = server_url else {
            return Err(setup_gaps);
        };
        let StoredSecret::Present(access_token) = &self.access_token else {
            return Err(setup_gaps);
        };
        Ok(HomeAssistantLogin {
            server_url: server_url.to_owned(),
            label: server_config.label.clone(),
            access_token: access_token.clone(),
        })
    }

    fn reconcile_areas(
        &mut self,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<HomeAssistantMessage> {
        let Some(home) = self.home.get() else {
            return NodeAction::None;
        };
        self.area_groups
            .retain(|placement, _| home.areas.iter().any(|area| area.placement == *placement));
        home.areas
            .iter()
            .map(|area| {
                let placement = area.placement.clone();
                let restored = if self.area_groups.contains_key(&placement) {
                    NodeAction::None
                } else {
                    let mut area_group = AreaGroup::from(&placement);
                    let restored = match &self.restored {
                        RestoredStates::Restored(stored) => area_group.update(
                            AreaMessage::State(NodeStateMessage::Restore(stored.clone())),
                            AreaInput { home: &self.home },
                            config,
                            clock,
                        ),
                        RestoredStates::Unrestored => NodeAction::None,
                    };
                    self.area_groups.insert(placement.clone(), area_group);
                    restored
                };
                let adopted = match self.area_groups.get_mut(&placement) {
                    Some(area_group) => area_group.adopt(
                        &area.entities,
                        AreaInput { home: &self.home },
                        config,
                        clock,
                    ),
                    None => NodeAction::None,
                };
                NodeAction::Batch(vec![restored, adopted])
                    .map(move |message| HomeAssistantMessage::Area(placement.clone(), message))
            })
            .collect()
    }

    fn service_call(
        &self,
        config: &Config,
        placement: AreaPlacement,
        entity_id: String,
        service_call: EntityServiceCall,
    ) -> NodeAction<HomeAssistantMessage> {
        let Ok(login) = self.login(config) else {
            return NodeAction::None;
        };
        let call = call_entity_service(login, entity_id.clone(), service_call);
        match service_call {
            EntityServiceCall::SetLevel { value, .. } => NodeAction::Run(
                ControlMessage::commit("Home Assistant level", value, call).map(
                    move |control_message| {
                        HomeAssistantMessage::Area(
                            placement.clone(),
                            AreaMessage::Indicator(KeyedChildEvent {
                                key: entity_id.clone(),
                                event: ChildEvent::Node(EntityRowMessage::Control(control_message)),
                            }),
                        )
                    },
                ),
            ),
            EntityServiceCall::Toggle | EntityServiceCall::Trigger(_) => {
                logged_failure_task(format!("Home Assistant call on {entity_id}"), call).into()
            }
        }
    }

    #[must_use]
    pub fn card(&self, key: &IndicatorKey, config: &Config, clock: Clock) -> CardOffer {
        if key.group == self.state.key {
            return CardOffer::Card(self.server_card(config, clock));
        }
        match self
            .area_groups
            .values()
            .find(|area_group| area_group.state.key == key.group)
        {
            Some(area_group) => area_group.card(
                &NodeName::Named(key.name.clone()),
                config,
                clock,
                AreaInput { home: &self.home },
            ),
            None => CardOffer::NoCard,
        }
    }

    fn forward_to_areas(
        &mut self,
        message: &NodeStateMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<HomeAssistantMessage> {
        NodeAction::Batch(
            self.area_groups
                .iter_mut()
                .map(|(placement, area_group)| {
                    let placement = placement.clone();
                    area_group
                        .update(
                            AreaMessage::State(message.clone()),
                            AreaInput { home: &self.home },
                            config,
                            clock,
                        )
                        .map(move |message| HomeAssistantMessage::Area(placement.clone(), message))
                })
                .collect(),
        )
    }

    fn subscribed_while_shown(&self) -> bool {
        self.area_groups.is_empty()
            || self.state.liveness() != Liveness::Closed
            || self.area_groups.values().any(|area_group| {
                area_group.state.liveness() != Liveness::Closed
                    || area_group
                        .indicators
                        .entries
                        .values()
                        .any(|entry| entry.state.liveness(&area_group.state) != Liveness::Closed)
            })
    }
}

impl Index<AreaPlacement> for HomeAssistantGroup {
    type Output = AreaGroup;

    fn index(&self, placement: AreaPlacement) -> &Self::Output {
        &self.area_groups[&placement]
    }
}

impl Display for HomeAssistantGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::HomeAssistant.title())
    }
}

impl PanelNode for HomeAssistantGroup {
    type ChildKey = AreaPlacement;
    type Child = AreaGroup;
    type ChildMessage = AreaMessage;
    type ChildInput<'parent> = AreaInput<'parent>;
    type Message = HomeAssistantMessage;

    fn child_keys(&self) -> impl Iterator<Item = AreaPlacement> {
        self.area_groups.keys().cloned()
    }
}

impl HomeAssistantGroup {
    pub fn update(
        &mut self,
        message: HomeAssistantMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<HomeAssistantMessage> {
        match message {
            HomeAssistantMessage::Home(delivery) => {
                self.home.receive(delivery, clock);
                self.reconcile_areas(config, clock)
            }
            HomeAssistantMessage::Area(
                placement,
                AreaMessage::Indicator(KeyedChildEvent {
                    key: entity_id,
                    event: ChildEvent::Node(EntityRowMessage::Call(service_call)),
                }),
            ) => self.service_call(config, placement, entity_id, service_call),
            HomeAssistantMessage::Area(placement, message) => {
                let Some(area_group) = self.area_groups.get_mut(&placement) else {
                    return NodeAction::None;
                };
                area_group
                    .update(message, AreaInput { home: &self.home }, config, clock)
                    .map(move |message| HomeAssistantMessage::Area(placement.clone(), message))
            }
            HomeAssistantMessage::State(message) => {
                self.system_bus.adopt(&message);
                self.restored.update(&message);
                let changed = self.state.update(message.clone());
                NodeAction::Batch(vec![
                    changed,
                    self.forward_to_areas(&message, config, clock),
                ])
            }
        }
    }

    pub fn subscription(&self, config: &Config) -> Subscription<HomeAssistantMessage> {
        match self.login(config) {
            Ok(login) if self.subscribed_while_shown() => self.system_bus.subscription(|bus| {
                source_subscription(LabelledHomeSource {
                    system_bus: bus,
                    home_assistant_login: login,
                })
                .map(HomeAssistantMessage::Home)
            }),
            Ok(_) | Err(_) => Subscription::none(),
        }
    }
}
