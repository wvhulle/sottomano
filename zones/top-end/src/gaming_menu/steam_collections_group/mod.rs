mod collection_game;
mod filtered_collection;
pub mod filtered_collections;
pub mod hand_picked_collection;

use corredo::popovers::MenuRowLayout;
use iced::{
    Alignment, Element, Subscription,
    widget::{Column, Row},
};
use sottomano_panel_nodes::group_indicators::node_tree::{
    CascadeGroup, DrawPlacement, NodeAction, NodeStateMessage, PanelNode, RestoredStates,
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    hover_cards::{
        IndicatorKey, hover_card_body::shown_hover_card::HoverCard,
        latest_source_value::LatestSourceValue,
    },
    indicator_group_key::{IndicatorGroupFamily, NodeName},
    menu_handles::node_key::NodeKey,
};
use sottomano_system_readings::{
    Source,
    steam_client_files::{
        steam_collections::{
            CollectionMembership, SteamCollection, SteamCollectionId, SteamCollections,
            SteamCollectionsSource,
        },
        steam_library_usage::{SteamLibraryUsage, SteamLibraryUsageSource},
    },
    theme_icons::icon_requests::IconRequest,
};
use sottomano_toml_config::Config;

use self::{
    filtered_collections::{FilteredCollections, FilteredCollectionsMessage},
    hand_picked_collection::{
        CollectionFromParent, HandPickedCollection, HandPickedCollectionMessage,
    },
};
use super::steam_library_entries::{LibraryEntry, library_entries, steam_game_icon_request};

#[derive(Debug, Clone)]
pub enum SteamCollectionsMessage {
    Collections(Result<SteamCollections, <SteamCollectionsSource as Source>::SourceError>),
    HandPicked(SteamCollectionId, HandPickedCollectionMessage),
    Filtered(FilteredCollectionsMessage),
    Shared(NodeStateMessage),
}

pub struct SteamCollectionsGroup {
    pub collections: LatestSourceValue<SteamCollectionsSource>,
    pub hand_picked: Vec<HandPickedCollection>,
    pub filtered: FilteredCollections,
    pub stored: RestoredStates,
}

impl Default for SteamCollectionsGroup {
    fn default() -> Self {
        Self {
            collections: LatestSourceValue::default(),
            hand_picked: Vec::new(),
            filtered: FilteredCollections::default(),
            stored: RestoredStates::Unrestored,
        }
    }
}

struct InstalledMembers<'library> {
    collection: &'library SteamCollection,
    members: Vec<LibraryEntry<'library>>,
}

fn installed_members<'library>(
    collections: &'library SteamCollections,
    library_usage: &'library SteamLibraryUsage,
) -> Vec<InstalledMembers<'library>> {
    collections
        .collections
        .iter()
        .filter_map(|collection| {
            let CollectionMembership::HandPicked(app_ids) = &collection.membership else {
                return None;
            };
            let members: Vec<LibraryEntry<'library>> = library_entries(library_usage)
                .filter(|entry| app_ids.contains(&entry.installed_app.app_id))
                .collect();
            (!members.is_empty()).then_some(InstalledMembers {
                collection,
                members,
            })
        })
        .collect()
}

impl SteamCollectionsGroup {
    #[must_use]
    pub fn icon_requests(&self) -> Vec<IconRequest> {
        self.hand_picked
            .iter()
            .flat_map(|collection| collection.games.iter())
            .map(|game| steam_game_icon_request(game.app_id))
            .collect()
    }

    pub fn reconciled_collections(
        &mut self,
        library: &LatestSourceValue<SteamLibraryUsageSource>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<SteamCollectionsMessage> {
        let Some(collections) = self.collections.get() else {
            return NodeAction::None;
        };
        let Some(library_usage) = library.get() else {
            return NodeAction::None;
        };
        self.filtered.reconcile_rows(
            collections
                .collections
                .iter()
                .filter(|collection| collection.membership == CollectionMembership::Filtered),
        );
        let listed = installed_members(collections, library_usage);
        self.hand_picked.retain(|group| {
            listed.iter().any(|installed| {
                installed.collection.collection_id == group.collection_id
                    && NodeName::Named(installed.collection.name.clone().into()) == group.name
            })
        });
        let restore_actions = listed
            .into_iter()
            .map(|installed| {
                let collection_id = installed.collection.collection_id.clone();
                if let Some(group) = self
                    .hand_picked
                    .iter_mut()
                    .find(|group| group.collection_id == collection_id)
                {
                    group.reconcile_games(installed.members);
                    return NodeAction::None;
                }
                let mut group = HandPickedCollection::new(
                    collection_id.clone(),
                    NodeName::Named(installed.collection.name.clone().into()),
                );
                let restored = match &self.stored {
                    RestoredStates::Restored(stored) => group.update(
                        HandPickedCollectionMessage::State(NodeStateMessage::Restore(
                            stored.clone(),
                        )),
                        config,
                        clock,
                        (),
                    ),
                    RestoredStates::Unrestored => NodeAction::None,
                };
                group.reconcile_games(installed.members);
                self.hand_picked.push(group);
                restored.map(move |message| {
                    SteamCollectionsMessage::HandPicked(collection_id.clone(), message)
                })
            })
            .collect();
        NodeAction::Batch(restore_actions)
    }

    #[must_use]
    pub fn cascade_groups<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        from_parent: CollectionFromParent<'node>,
        layout: MenuRowLayout,
        open_submenus: &[NodeKey],
    ) -> Vec<CascadeGroup<'node, SteamCollectionsMessage>> {
        let place = DrawPlacement::GroupRow(layout);
        let filtered = (!self.filtered.collection_rows.is_empty()).then(|| {
            CascadeGroup::with_rows_when_open(
                self.filtered.state.key.clone(),
                self.filtered.view(config, clock, place, (), ()),
                open_submenus,
                || self.filtered.rows_view(config, clock, layout),
            )
            .map(SteamCollectionsMessage::Filtered)
        });
        self.hand_picked
            .iter()
            .map(|group| {
                let collection_id = group.collection_id.clone();
                CascadeGroup::with_rows_when_open(
                    group.state.key.clone(),
                    group.view(config, clock, place, from_parent, ()),
                    open_submenus,
                    || group.rows_view(config, clock, from_parent, layout),
                )
                .map(move |message| {
                    SteamCollectionsMessage::HandPicked(collection_id.clone(), message)
                })
            })
            .chain(filtered)
            .collect()
    }

    #[must_use]
    pub fn card(
        &self,
        key: &IndicatorKey,
        from_parent: CollectionFromParent<'_>,
        config: &Config,
        clock: Clock,
    ) -> Option<HoverCard> {
        let row = NodeName::Named(key.name.clone());
        match key.group.family {
            IndicatorGroupFamily::SteamFilteredCollections => {
                self.filtered.card(config, clock, &row)
            }
            _ => self
                .hand_picked
                .iter()
                .find(|group| group.state.key == key.group)?
                .card(config, clock, from_parent, &row),
        }
    }
}

impl PanelNode for SteamCollectionsGroup {
    type Message = SteamCollectionsMessage;
    type FromParent<'parent> = CollectionFromParent<'parent>;
    type ParentState<'parent> = &'parent LatestSourceValue<SteamLibraryUsageSource>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, SteamCollectionsMessage> {
        let filtered = (!self.filtered.collection_rows.is_empty()).then(|| {
            self.filtered
                .view(config, clock, placement, (), ())
                .map(SteamCollectionsMessage::Filtered)
        });
        let headers: Vec<Element<'node, SteamCollectionsMessage>> = self
            .hand_picked
            .iter()
            .map(|group| {
                let collection_id = group.collection_id.clone();
                group
                    .view(config, clock, placement, from_parent, ())
                    .map(move |message| {
                        SteamCollectionsMessage::HandPicked(collection_id.clone(), message)
                    })
            })
            .chain(filtered)
            .collect();
        match placement {
            DrawPlacement::PanelItem | DrawPlacement::Handle(_) => Row::with_children(headers)
                .align_y(Alignment::Center)
                .into(),
            DrawPlacement::IndicatorRow(_) | DrawPlacement::GroupRow(_) => {
                Column::with_children(headers).into()
            }
        }
    }

    fn update(
        &mut self,
        message: SteamCollectionsMessage,
        config: &Config,
        clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<SteamCollectionsMessage> {
        match message {
            SteamCollectionsMessage::Collections(delivery) => {
                self.collections.receive(delivery, clock);
                self.reconciled_collections(parent_state, config, clock)
            }
            SteamCollectionsMessage::HandPicked(collection_id, message) => {
                let Some(group) = self
                    .hand_picked
                    .iter_mut()
                    .find(|group| group.collection_id == collection_id)
                else {
                    return NodeAction::None;
                };
                group
                    .update(message, config, clock, ())
                    .map(move |message| {
                        SteamCollectionsMessage::HandPicked(collection_id.clone(), message)
                    })
            }
            SteamCollectionsMessage::Filtered(message) => self
                .filtered
                .update(message, config, clock, ())
                .map(SteamCollectionsMessage::Filtered),
            SteamCollectionsMessage::Shared(shared) => {
                self.stored.update(&shared);
                let filtered_action = self
                    .filtered
                    .update(
                        FilteredCollectionsMessage::State(shared.clone()),
                        config,
                        clock,
                        (),
                    )
                    .map(SteamCollectionsMessage::Filtered);
                let group_actions = self
                    .hand_picked
                    .iter_mut()
                    .map(|group| {
                        let collection_id = group.collection_id.clone();
                        group
                            .update(
                                HandPickedCollectionMessage::State(shared.clone()),
                                config,
                                clock,
                                (),
                            )
                            .map(move |message| {
                                SteamCollectionsMessage::HandPicked(collection_id.clone(), message)
                            })
                    })
                    .collect();
                NodeAction::Batch(vec![filtered_action, NodeAction::Batch(group_actions)])
            }
        }
    }

    fn subscription(
        &self,
        _config: &Config,
        _parent_state: Self::ParentState<'_>,
    ) -> Subscription<SteamCollectionsMessage> {
        source_subscription(SteamCollectionsSource).map(SteamCollectionsMessage::Collections)
    }
}
