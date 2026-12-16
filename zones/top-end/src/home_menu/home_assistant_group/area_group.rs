use std::{borrow::Cow, collections::BTreeMap, mem::take};

use corredo::{
    popovers::{MenuItem, MenuRow, MenuRowContent, MenuRowEmphasis, MenuRowLayout},
    theming::text_color,
};
use iced::{
    Alignment, Element,
    widget::{Row, row},
};
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage, PanelItem,
    PanelNode, PinState, RestoredStates,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::shown_hover_card::HoverCard, latest_source_value::LatestSourceValue,
    },
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    shell_theme::{
        engaged_looks::glyph_looks, menu_row_metrics::menu_metrics, status_look::StatusLook,
    },
};
use sottomano_system_readings::home_assistant_entities::{AreaPlacement, HomeEntity, LabelledHome};
use sottomano_toml_config::Config;

use super::entity_row::{EntityRow, EntityRowMessage};

const UNPLACED_AREA_KEY: &str = "unplaced";
const UNPLACED_AREA_TITLE: &str = "No area";

pub struct AreaGroup {
    pub name: NodeName,
    pub entity_rows: BTreeMap<String, EntityRow>,
    pub state: GroupState,
}

#[derive(Debug, Clone)]
pub enum AreaMessage {
    Entity(String, EntityRowMessage),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for AreaMessage {
    fn from(message: NodeStateMessage) -> Self {
        AreaMessage::State(message)
    }
}

fn area_glyph() -> IconGlyph {
    Phosphor::House(Weight::Regular).into()
}

impl AreaGroup {
    #[must_use]
    pub fn new(placement: &AreaPlacement) -> Self {
        let (durable_key, title) = match placement {
            AreaPlacement::Named { area_name, area_id } => (area_id.clone(), area_name.clone()),
            AreaPlacement::Unplaced => {
                (UNPLACED_AREA_KEY.to_owned(), UNPLACED_AREA_TITLE.to_owned())
            }
        };
        Self {
            name: NodeName::Named(Cow::Owned(title)),
            entity_rows: BTreeMap::new(),
            state: GroupState::from(IndicatorGroupIdentity::durable(
                IndicatorGroupFamily::HomeArea,
                durable_key,
            )),
        }
    }

    pub fn adopt(&mut self, entities: Vec<HomeEntity>, restored: &RestoredStates) {
        let mut previous_rows = take(&mut self.entity_rows);
        self.entity_rows = entities
            .into_iter()
            .map(|entity| {
                let entity_id = entity.entity_id.clone();
                let entity_row = if let Some(kept_row) = previous_rows.remove(&entity_id) {
                    kept_row.adopt(entity)
                } else {
                    let mut row_state = IndicatorState::from(
                        self.state
                            .row_key(&NodeName::Named(Cow::Owned(entity_id.clone()))),
                    );
                    restored.prepare(&mut row_state);
                    EntityRow::created(entity, row_state)
                };
                (entity_id, entity_row)
            })
            .collect();
    }

    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
        home: &'node LatestSourceValue<LabelledHome>,
    ) -> Vec<MenuItem<'node, AreaMessage>> {
        self.entity_rows
            .iter()
            .map(|(entity_id, entity_row)| {
                entity_row.state.menu_item(
                    entity_row
                        .view(
                            config,
                            clock,
                            DrawPlacement::MenuRow(layout),
                            home,
                            &self.state,
                        )
                        .map(move |message| AreaMessage::Entity(entity_id.clone(), message)),
                    &self.state,
                )
            })
            .collect()
    }

    #[must_use]
    pub fn card(
        &self,
        config: &Config,
        clock: Clock,
        row: &NodeName,
        home: &LatestSourceValue<LabelledHome>,
    ) -> Option<HoverCard> {
        self.entity_rows
            .get(&row.to_string())
            .map(|entity_row| entity_row.hover_card(config, clock, home, &self.state))
    }

    fn forward_to_rows(
        &mut self,
        message: &NodeStateMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<AreaMessage> {
        NodeAction::Batch(
            self.entity_rows
                .iter_mut()
                .map(|(entity_id, entity_row)| {
                    let entity_id = entity_id.clone();
                    entity_row
                        .update(
                            EntityRowMessage::State(message.clone()),
                            config,
                            clock,
                            &self.state,
                        )
                        .map(move |message| AreaMessage::Entity(entity_id.clone(), message))
                })
                .collect(),
        )
    }
}

impl PanelNode for AreaGroup {
    type Message = AreaMessage;
    type FromParent<'parent> = &'parent LatestSourceValue<LabelledHome>;
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        home: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, AreaMessage> {
        let icon_size = config.theme.font.icon_size_px;
        match placement {
            DrawPlacement::MenuHeader(layout) | DrawPlacement::MenuRow(layout) => MenuRow::new(
                MenuRowContent::new(self.name.to_string())
                    .icon(glyph_looks(area_glyph(), StatusLook::default(), icon_size))
                    .toggles(self.state.toggles(config, MenuRowEmphasis::Plain)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => {
                let pinned_group: Vec<Element<'node, AreaMessage>> = match self.state.pin {
                    PinState::Pinned => vec![
                        PanelItem::new(area_glyph().view(icon_size, text_color))
                            .group_view(&self.state, config),
                    ],
                    PinState::Unpinned => Vec::new(),
                };
                Row::with_children(
                    pinned_group.into_iter().chain(
                        self.entity_rows
                            .iter()
                            .filter(|(_entity_id, entity_row)| {
                                entity_row.state.effective_pin(&self.state) == PinState::Pinned
                            })
                            .map(|(entity_id, entity_row)| {
                                entity_row
                                    .view(
                                        config,
                                        clock,
                                        DrawPlacement::PanelItem,
                                        home,
                                        &self.state,
                                    )
                                    .map(move |message| {
                                        AreaMessage::Entity(entity_id.clone(), message)
                                    })
                            }),
                    ),
                )
                .align_y(Alignment::Center)
                .into()
            }
            DrawPlacement::Handle(_) => row![area_glyph().view(icon_size, text_color)]
                .align_y(Alignment::Center)
                .into(),
        }
    }

    fn update(
        &mut self,
        message: AreaMessage,
        config: &Config,
        clock: Clock,
        _parent_state: Self::ParentState<'_>,
    ) -> NodeAction<AreaMessage> {
        match message {
            AreaMessage::Entity(entity_id, message) => {
                let Some(entity_row) = self.entity_rows.get_mut(&entity_id) else {
                    return NodeAction::None;
                };
                entity_row
                    .update(message, config, clock, &self.state)
                    .map(move |message| AreaMessage::Entity(entity_id.clone(), message))
            }
            AreaMessage::State(
                message
                @ (NodeStateMessage::Restore(_) | NodeStateMessage::BusConnectionChanged(_)),
            ) => {
                let restored = self.state.update(message.clone());
                NodeAction::Batch(vec![
                    restored,
                    self.forward_to_rows(&message, config, clock),
                ])
            }
            AreaMessage::State(message) => {
                let changed = self.state.update(message);
                NodeAction::Batch(vec![
                    changed,
                    self.forward_to_rows(&NodeStateMessage::GroupChanged, config, clock),
                ])
            }
        }
    }
}
