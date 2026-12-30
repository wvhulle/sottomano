use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::theming::text_color;
use iced::Subscription;
use sottomano_panel_nodes::group_indicators::{
    node_tree::{
        ChildEvent, DrawPlacement, GroupHeadline, GroupNode, GroupState, HeadlineValue,
        IndicatorNode, KeyedChildEvent, KeyedGroupMessage, ListedIndicator, Liveness, NodeAction,
        NodeGestures, NodeStateMessage, group_state_changed, panel_node::PanelNode,
    },
    slider_control::ControlMessage,
};
use sottomano_surfaces::{
    background_runtime::{background_work::logged_failure_task, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::latest_source_value::LatestSourceValue,
    menu_handles::menu_group_keys::HomeGroupKey,
};
use sottomano_system_commands::home_assistant_services::{EntityServiceCall, call_entity_service};
use sottomano_system_readings::home_assistant_entities::{
    AreaPlacement, HomeEntity, LabelledHomeSource,
};
use sottomano_toml_config::Config;

use super::entity_row::{EntityRow, EntityRowMessage};
use crate::home_menu::{HomeInput, HomeMenu, menu_routing::HomeMenuMessage};

const UNPLACED_AREA_KEY: &str = "unplaced";
const UNPLACED_AREA_TITLE: &str = "No area";

pub struct AreaGroup {
    pub placement: AreaPlacement,
    pub title: String,
    pub indicators: BTreeMap<String, Box<dyn IndicatorNode<AreaGroup>>>,
    pub state: GroupState,
}

#[derive(Clone, Copy)]
pub struct AreaInput<'parent> {
    pub home: &'parent LatestSourceValue<LabelledHomeSource>,
}

impl<'parent> AreaInput<'parent> {
    #[must_use]
    pub fn entity(self, entity_id: &str) -> Option<&'parent HomeEntity> {
        self.home
            .get()?
            .areas
            .iter()
            .flat_map(|area| &area.entities)
            .find(|entity| entity.entity_id == entity_id)
    }
}

#[derive(Debug, Clone)]
pub enum AreaMessage {
    Indicator(KeyedChildEvent<String, EntityRowMessage>),
    State(NodeStateMessage),
}

impl From<KeyedChildEvent<String, EntityRowMessage>> for AreaMessage {
    fn from(event: KeyedChildEvent<String, EntityRowMessage>) -> Self {
        AreaMessage::Indicator(event)
    }
}

impl From<NodeStateMessage> for AreaMessage {
    fn from(message: NodeStateMessage) -> Self {
        AreaMessage::State(message)
    }
}

impl Index<String> for AreaGroup {
    type Output = dyn IndicatorNode<AreaGroup>;

    fn index(&self, key: String) -> &Self::Output {
        self.indicators[&key].as_ref()
    }
}

impl PanelNode for AreaGroup {
    type ChildKey = String;
    type Child = dyn IndicatorNode<AreaGroup>;
    type ChildMessage = EntityRowMessage;
    type ChildInput<'parent> = AreaInput<'parent>;
    type Message = AreaMessage;

    fn child_keys(&self) -> impl Iterator<Item = String> {
        self.indicators.keys().cloned()
    }
}

impl Display for AreaGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.title)
    }
}

impl From<&AreaPlacement> for AreaGroup {
    fn from(placement: &AreaPlacement) -> Self {
        let (_durable_key, title) = match placement {
            AreaPlacement::Named { area_name, area_id } => (area_id.clone(), area_name.clone()),
            AreaPlacement::Unplaced => {
                (UNPLACED_AREA_KEY.to_owned(), UNPLACED_AREA_TITLE.to_owned())
            }
        };
        Self {
            placement: placement.clone(),
            title,
            indicators: BTreeMap::new(),
            state: GroupState::default(),
        }
    }
}

impl AreaGroup {
    pub(crate) fn discovered_glyph() -> IconGlyph {
        Phosphor::House(Weight::Regular).into()
    }
}

impl GroupNode for AreaGroup {
    type Parent = HomeMenu;

    fn discovered_indicators() -> Vec<ListedIndicator> {
        vec![
            ListedIndicator::discovered(
                Phosphor::HouseLine(Weight::Regular).into(),
                "Each entity",
                EntityRow::listed_sections(),
            )
            .pressed(&EntityRow::listed_presses()),
        ]
    }

    fn group_state(&self) -> &GroupState {
        &self.state
    }

    fn child_input<'node>(&'node self, input: HomeInput<'node>) -> AreaInput<'node> {
        AreaInput { home: input.home }
    }

    fn node_glyph(&self) -> IconGlyph {
        Self::discovered_glyph()
    }

    fn headline<'node>(
        &'node self,
        _input: HomeInput<'node>,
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
        group_key: &HomeGroupKey,
        message: AreaMessage,
        input: HomeInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<AreaMessage> {
        match message {
            AreaMessage::Indicator(KeyedChildEvent {
                key: entity_id,
                event: ChildEvent::Node(EntityRowMessage::Call(service_call)),
            }) => {
                let Ok(login) = input.login(config) else {
                    return NodeAction::None;
                };
                let call = call_entity_service(login, entity_id.clone(), service_call);
                match service_call {
                    EntityServiceCall::SetLevel { value, .. } => NodeAction::Run(
                        ControlMessage::write_level("Home Assistant level", value, call).map(
                            move |control_message| {
                                AreaMessage::Indicator(KeyedChildEvent {
                                    key: entity_id.clone(),
                                    event: ChildEvent::Node(EntityRowMessage::Control(
                                        control_message,
                                    )),
                                })
                            },
                        ),
                    ),
                    EntityServiceCall::Toggle | EntityServiceCall::Trigger(_) => {
                        logged_failure_task(format!("Home Assistant call on {entity_id}"), call)
                            .into()
                    }
                }
            }
            AreaMessage::Indicator(keyed) => Self::update_indicator(
                &mut self.indicators,
                keyed,
                AreaInput { home: input.home },
                group_key,
                &self.state,
                config,
                clock,
            ),
            AreaMessage::State(message) => {
                group_state_changed(&mut self.indicators, message, group_key, &mut self.state)
            }
        }
    }

    fn parent_reading_changed(
        &mut self,
        group_key: &HomeGroupKey,
        input: HomeInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<AreaMessage> {
        let Some(area) = input.home.get().and_then(|home| {
            home.areas
                .iter()
                .find(|area| area.placement == self.placement)
        }) else {
            return NodeAction::None;
        };
        self.indicators.retain(|entity_id, _node| {
            area.entities
                .iter()
                .any(|entity| entity.entity_id == *entity_id)
        });
        let fresh_entities: Vec<&HomeEntity> = area
            .entities
            .iter()
            .filter(|entity| !self.indicators.contains_key(&entity.entity_id))
            .collect();
        fresh_entities.into_iter().for_each(|entity| {
            Self::renew_indicator(
                &mut self.indicators,
                (
                    entity.entity_id.clone(),
                    Box::new(EntityRow::from(entity.clone())),
                ),
                group_key,
                &self.state,
            );
        });
        Self::readings_changed(
            &mut self.indicators,
            |_entity_id| true,
            AreaInput { home: input.home },
            group_key,
            config,
            clock,
        )
    }

    fn parent_reading_liveness(&self) -> Liveness {
        self.liveness_among(self.child_keys(), &self.state)
            .min(self.state.liveness())
    }

    fn subscription(&self, _input: HomeInput<'_>, _config: &Config) -> Subscription<AreaMessage> {
        Subscription::none()
    }
}

impl From<KeyedGroupMessage<HomeGroupKey, AreaMessage>> for HomeMenuMessage {
    fn from(keyed: KeyedGroupMessage<HomeGroupKey, AreaMessage>) -> Self {
        let HomeGroupKey::Area(placement) = keyed.key else {
            unreachable!("only an area sends area messages")
        };
        HomeMenuMessage::Area(placement, keyed.message)
    }
}

impl TryFrom<HomeMenuMessage> for AreaMessage {
    type Error = HomeMenuMessage;

    fn try_from(message: HomeMenuMessage) -> Result<Self, HomeMenuMessage> {
        match message {
            HomeMenuMessage::Area(_placement, message) => Ok(message),
            other => Err(other),
        }
    }
}
