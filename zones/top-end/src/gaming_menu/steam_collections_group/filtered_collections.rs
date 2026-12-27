use corredo::popovers::{MenuItem, MenuRow, MenuRowContent, MenuRowLayout};
use iced::{
    Alignment, Element,
    widget::{Row, row},
};
use sottomano_panel_nodes::group_indicators::{
    node_tree::{
        CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage,
        PanelItem, PanelNode, PinState, RestoredStates,
    },
    row_selection::RowSelection,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::hover_card_body::shown_hover_card::HoverCard,
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupKey, NodeName},
    localized_text::localized_quantities::Quantity,
    shell_theme::{menu_row_metrics::menu_metrics, themed_text::panel_text},
};
use sottomano_system_readings::steam_client_files::steam_collections::{
    SteamCollection, SteamCollectionId,
};
use sottomano_toml_config::Config;

use super::filtered_collection::{FilteredCollection, FilteredCollectionMessage, funnel_view};

pub struct FilteredCollections {
    pub collection_rows: Vec<FilteredCollection>,
    pub stored: RestoredStates,
    pub state: GroupState,
}

#[derive(Debug, Clone)]
pub enum FilteredCollectionsMessage {
    Collection(SteamCollectionId, FilteredCollectionMessage),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for FilteredCollectionsMessage {
    fn from(message: NodeStateMessage) -> Self {
        FilteredCollectionsMessage::State(message)
    }
}

impl Default for FilteredCollections {
    fn default() -> Self {
        Self {
            collection_rows: Vec::new(),
            stored: RestoredStates::Unrestored,
            state: GroupState::from(IndicatorGroupKey::sole(
                IndicatorGroupFamily::SteamFilteredCollections,
            )),
        }
    }
}

impl FilteredCollections {
    #[must_use]
    pub fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::SteamFilteredCollections.title())
    }

    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, FilteredCollectionsMessage>> {
        self.placed_rows(
            config,
            clock,
            DrawPlacement::IndicatorRow(layout),
            RowSelection::Listed,
            |row_state: &IndicatorState, element| row_state.menu_item(element, &self.state),
        )
    }

    fn placed_rows<'node, Placed>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: DrawPlacement,
        selection: RowSelection,
        placed: impl Fn(&IndicatorState, Element<'node, FilteredCollectionsMessage>) -> Placed,
    ) -> Vec<Placed> {
        self.collection_rows
            .iter()
            .filter(|collection_row| {
                selection.admits(collection_row.state.effective_pin(&self.state))
            })
            .map(|collection_row| {
                let collection_id = collection_row.collection_id.clone();
                placed(
                    &collection_row.state,
                    collection_row
                        .view(config, clock, place, (), &self.state)
                        .map(move |message| {
                            FilteredCollectionsMessage::Collection(collection_id.clone(), message)
                        }),
                )
            })
            .collect()
    }

    #[must_use]
    pub fn card(&self, config: &Config, clock: Clock, row: &NodeName) -> Option<HoverCard> {
        let collection_row = self
            .collection_rows
            .iter()
            .find(|collection_row| collection_row.name() == *row)?;
        Some(collection_row.hover_card(config, clock, (), &self.state))
    }

    pub fn reconcile_rows<'collections>(
        &mut self,
        filtered: impl IntoIterator<Item = &'collections SteamCollection>,
    ) {
        let filtered: Vec<&SteamCollection> = filtered.into_iter().collect();
        self.collection_rows.retain(|collection_row| {
            filtered.iter().any(|collection| {
                collection.collection_id == collection_row.collection_id
                    && collection.name == collection_row.collection_name
            })
        });
        filtered.into_iter().for_each(|collection| {
            if self
                .collection_rows
                .iter()
                .any(|collection_row| collection_row.collection_id == collection.collection_id)
            {
                return;
            }
            let mut state = IndicatorState::from(
                self.state
                    .row_key(&NodeName::Named(collection.name.clone().into())),
            );
            self.stored.prepare(&mut state);
            self.collection_rows.push(FilteredCollection {
                collection_id: collection.collection_id.clone(),
                collection_name: collection.name.clone(),
                state,
            });
        });
    }

    fn forward_to_rows(
        &mut self,
        message: &NodeStateMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<FilteredCollectionsMessage> {
        NodeAction::Batch(
            self.collection_rows
                .iter_mut()
                .map(|collection_row| {
                    let collection_id = collection_row.collection_id.clone();
                    collection_row
                        .update(
                            FilteredCollectionMessage::State(message.clone()),
                            config,
                            clock,
                            &self.state,
                        )
                        .map(move |message| {
                            FilteredCollectionsMessage::Collection(collection_id.clone(), message)
                        })
                })
                .collect(),
        )
    }
}

impl PanelNode for FilteredCollections {
    type Message = FilteredCollectionsMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, FilteredCollectionsMessage> {
        let summary = panel_text(
            &config.theme.font,
            format!(
                "{} collections",
                Quantity::count(self.collection_rows.len()).localized_text(config.calendar.locale)
            ),
        );
        match placement {
            DrawPlacement::GroupRow(layout) | DrawPlacement::IndicatorRow(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| funnel_view(config))
                    .value(summary)
                    .toggles(self.state.toggles(config, [])),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => {
                let headline = (self.state.pin == PinState::Pinned).then(|| {
                    PanelItem::new(funnel_view(config))
                        .value(summary.into())
                        .group_view(&self.state, config)
                });
                Row::with_children(headline.into_iter().chain(self.placed_rows(
                    config,
                    clock,
                    placement,
                    RowSelection::Pinned,
                    |_row_state, element| element,
                )))
                .align_y(Alignment::Center)
                .into()
            }
            DrawPlacement::Handle(_) => row![funnel_view(config), summary]
                .spacing(config.theme.spacing.item_gap)
                .align_y(Alignment::Center)
                .into(),
        }
    }

    fn update(
        &mut self,
        message: FilteredCollectionsMessage,
        config: &Config,
        clock: Clock,
        _parent_state: Self::ParentState<'_>,
    ) -> NodeAction<FilteredCollectionsMessage> {
        match message {
            FilteredCollectionsMessage::Collection(collection_id, message) => {
                let Some(collection_row) = self
                    .collection_rows
                    .iter_mut()
                    .find(|collection_row| collection_row.collection_id == collection_id)
                else {
                    return NodeAction::None;
                };
                collection_row
                    .update(message, config, clock, &self.state)
                    .map(move |message| {
                        FilteredCollectionsMessage::Collection(collection_id.clone(), message)
                    })
            }
            FilteredCollectionsMessage::State(
                message
                @ (NodeStateMessage::Restore(_) | NodeStateMessage::BusConnectionChanged(_)),
            ) => {
                self.stored.update(&message);
                let restored = self.state.update(message.clone());
                NodeAction::Batch(vec![
                    restored,
                    self.forward_to_rows(&message, config, clock),
                ])
            }
            FilteredCollectionsMessage::State(message) => {
                let changed = self.state.update(message);
                NodeAction::Batch(vec![
                    changed,
                    self.forward_to_rows(&NodeStateMessage::GroupChanged, config, clock),
                ])
            }
        }
    }
}
