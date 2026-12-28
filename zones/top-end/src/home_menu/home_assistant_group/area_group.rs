use std::{
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{
    popovers::{MenuItem, MenuRowLayout},
    theming::text_color,
};
use iced::Element;
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardOffer, ChildNodes, DrawPlacement, GroupHeadline, GroupState, HeadlineValue, IndicatorNode,
    KeyedChildEvent, NodeAction, NodeGestures, NodeStateMessage, panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::latest_source_value::LatestSourceValue,
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupKey, NodeName},
};
use sottomano_system_readings::home_assistant_entities::{
    AreaPlacement, HomeEntity, LabelledHomeSource,
};
use sottomano_toml_config::Config;

use super::entity_row::{EntityRow, EntityRowMessage};

const UNPLACED_AREA_KEY: &str = "unplaced";
const UNPLACED_AREA_TITLE: &str = "No area";

pub struct AreaGroup {
    pub title: String,
    pub indicators: ChildNodes<AreaGroup>,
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
        &self.indicators[key]
    }
}

impl PanelNode for AreaGroup {
    type ChildKey = String;
    type Child = dyn IndicatorNode<AreaGroup>;
    type ChildMessage = EntityRowMessage;
    type ChildInput<'parent> = AreaInput<'parent>;
    type Message = AreaMessage;

    fn child_keys(&self) -> impl Iterator<Item = String> {
        self.indicators.entries.keys().cloned()
    }
}

impl Display for AreaGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.title)
    }
}

impl From<&AreaPlacement> for AreaGroup {
    fn from(placement: &AreaPlacement) -> Self {
        let (durable_key, title) = match placement {
            AreaPlacement::Named { area_name, area_id } => (area_id.clone(), area_name.clone()),
            AreaPlacement::Unplaced => {
                (UNPLACED_AREA_KEY.to_owned(), UNPLACED_AREA_TITLE.to_owned())
            }
        };
        Self {
            title,
            indicators: ChildNodes::default(),
            state: GroupState::from(IndicatorGroupKey::durable(
                IndicatorGroupFamily::HomeArea,
                durable_key,
            )),
        }
    }
}

impl AreaGroup {
    pub fn adopt(
        &mut self,
        entities: &[HomeEntity],
        input: AreaInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<AreaMessage> {
        self.indicators.entries.retain(|entity_id, _entry| {
            entities.iter().any(|entity| entity.entity_id == *entity_id)
        });
        let fresh_entities: Vec<&HomeEntity> = entities
            .iter()
            .filter(|entity| !self.indicators.entries.contains_key(&entity.entity_id))
            .collect();
        fresh_entities.into_iter().for_each(|entity| {
            self.indicators.renew_quiet(
                &self.state,
                entity.entity_id.clone(),
                EntityRow::from(entity.clone()),
            );
        });
        self.indicators
            .all_readings_changed(input, &self.state, config, clock)
    }

    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
        input: AreaInput<'node>,
    ) -> Vec<MenuItem<'node, AreaMessage>> {
        self.indicators
            .menu_rows(input, &self.state, config, clock, layout)
    }

    #[must_use]
    pub fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        input: AreaInput<'node>,
    ) -> Element<'node, AreaMessage> {
        let icon = IconGlyph::from(Phosphor::House(Weight::Regular))
            .view(config.theme.font.icon_size_px, text_color);
        self.indicators.group_view(
            GroupHeadline {
                title: self.to_string(),
                icon,
                value: HeadlineValue::Absent,
                gestures: NodeGestures::default(),
            },
            input,
            &self.state,
            config,
            clock,
            placement,
        )
    }

    #[must_use]
    pub fn card(
        &self,
        row: &NodeName,
        config: &Config,
        clock: Clock,
        input: AreaInput<'_>,
    ) -> CardOffer {
        self.indicators.named_card(row, input, config, clock)
    }

    pub fn update(
        &mut self,
        message: AreaMessage,
        input: AreaInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<AreaMessage> {
        match message {
            AreaMessage::Indicator(KeyedChildEvent { key, event }) => {
                self.indicators
                    .update(key, event, input, &self.state, config, clock)
            }
            AreaMessage::State(message) => self.indicators.state_changed(message, &mut self.state),
        }
    }
}
