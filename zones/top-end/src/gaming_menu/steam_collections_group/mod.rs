mod collection_game;
mod filtered_collection;
pub mod filtered_collections;
pub mod hand_picked_collection;

use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::popovers::MenuRowLayout;
use iced::{
    Alignment, Element, Subscription,
    widget::{Column, Row},
};
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardOffer, CascadeGroup, DrawPlacement, NodeAction, NodeStateMessage, Presence, RestoredStates,
    panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    hover_cards::{IndicatorKey, latest_source_value::LatestSourceValue},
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
        steam_library_usage::SteamLibraryUsage,
    },
    theme_icons::icon_requests::IconRequest,
};
use sottomano_toml_config::Config;

use self::{
    filtered_collections::{FilteredCollections, FilteredCollectionsMessage},
    hand_picked_collection::{CollectionInput, HandPickedCollection, HandPickedCollectionMessage},
};
use super::steam_library_entries::{
    LibraryEntry, SteamLibraryReading, library_entries, steam_game_icon_request,
};

#[derive(Debug, Clone)]
pub enum SteamCollectionsMessage {
    Collections(Result<SteamCollections, <SteamCollectionsSource as Source>::SourceError>),
    HandPicked(SteamCollectionId, HandPickedCollectionMessage),
    Filtered(FilteredCollectionsMessage),
    Shared(NodeStateMessage),
}

pub struct SteamCollectionsGroup {
    pub collections: LatestSourceValue<SteamCollectionsSource>,
    pub hand_picked: BTreeMap<SteamCollectionId, HandPickedCollection>,
    pub filtered: FilteredCollections,
    pub stored: RestoredStates,
}

impl Default for SteamCollectionsGroup {
    fn default() -> Self {
        Self {
            collections: LatestSourceValue::default(),
            hand_picked: BTreeMap::new(),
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

fn collection_action(
    collection_id: SteamCollectionId,
    action: NodeAction<HandPickedCollectionMessage>,
) -> NodeAction<SteamCollectionsMessage> {
    action.map(move |message| SteamCollectionsMessage::HandPicked(collection_id.clone(), message))
}

impl Index<SteamCollectionId> for SteamCollectionsGroup {
    type Output = HandPickedCollection;

    fn index(&self, collection_id: SteamCollectionId) -> &Self::Output {
        &self.hand_picked[&collection_id]
    }
}

impl Display for SteamCollectionsGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::SteamCollection.title())
    }
}

impl PanelNode for SteamCollectionsGroup {
    type ChildKey = SteamCollectionId;
    type Child = HandPickedCollection;
    type ChildMessage = HandPickedCollectionMessage;
    type ChildInput<'parent> = CollectionInput<'parent>;
    type Message = SteamCollectionsMessage;

    fn child_keys(&self) -> impl Iterator<Item = SteamCollectionId> {
        self.hand_picked.keys().cloned()
    }
}

impl SteamCollectionsGroup {
    #[must_use]
    pub fn icon_requests(&self) -> Vec<IconRequest> {
        self.hand_picked
            .values()
            .flat_map(PanelNode::child_keys)
            .map(|app| steam_game_icon_request(app.app_id))
            .collect()
    }

    pub fn reconciled_collections(
        &mut self,
        library: &SteamLibraryReading,
    ) -> NodeAction<SteamCollectionsMessage> {
        let Some(collections) = self.collections.get() else {
            return NodeAction::None;
        };
        let Some(library_usage) = library.get() else {
            return NodeAction::None;
        };
        self.filtered.reconcile_collections(
            collections
                .collections
                .iter()
                .filter(|collection| collection.membership == CollectionMembership::Filtered),
        );
        let listed = installed_members(collections, library_usage);
        self.hand_picked.retain(|collection_id, _group| {
            listed
                .iter()
                .any(|installed| installed.collection.collection_id == *collection_id)
        });
        listed
            .into_iter()
            .map(|installed| {
                let collection_id = installed.collection.collection_id.clone();
                let name = NodeName::Named(installed.collection.name.clone().into());
                if let Some(group) = self.hand_picked.get_mut(&collection_id) {
                    group.name = name;
                    group.reconcile_games(installed.members);
                    return NodeAction::None;
                }
                let mut group = HandPickedCollection::new(collection_id.clone(), name);
                let restored = match &self.stored {
                    RestoredStates::Restored(stored) => {
                        group.update(HandPickedCollectionMessage::State(
                            NodeStateMessage::Restore(stored.clone()),
                        ))
                    }
                    RestoredStates::Unrestored => NodeAction::None,
                };
                group.reconcile_games(installed.members);
                self.hand_picked.insert(collection_id.clone(), group);
                collection_action(collection_id, restored)
            })
            .collect()
    }

    #[must_use]
    pub fn cascade_groups<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        input: CollectionInput<'node>,
        layout: MenuRowLayout,
        open_submenus: &[NodeKey],
    ) -> Vec<CascadeGroup<'node, SteamCollectionsMessage>> {
        let place = DrawPlacement::GroupRow(layout);
        let filtered = (self.filtered.presence() == Presence::Listed).then(|| {
            CascadeGroup::with_rows_when_open(
                self.filtered.state.key.clone(),
                self.filtered.view(config, clock, place),
                open_submenus,
                || self.filtered.rows_view(config, clock, layout),
            )
            .map(SteamCollectionsMessage::Filtered)
        });
        self.hand_picked
            .iter()
            .map(|(collection_id, group)| {
                let collection_id = collection_id.clone();
                CascadeGroup::with_rows_when_open(
                    group.state.key.clone(),
                    group.view(input, config, clock, place),
                    open_submenus,
                    || group.rows_view(input, config, clock, layout),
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
        input: CollectionInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> CardOffer {
        let row = NodeName::Named(key.name.clone());
        if key.group == self.filtered.state.key {
            return self.filtered.card(&row, config, clock);
        }
        match self
            .hand_picked
            .values()
            .find(|group| group.state.key == key.group)
        {
            Some(group) => group.card(input, &row, config, clock),
            None => CardOffer::NoCard,
        }
    }

    #[must_use]
    pub fn view<'node>(
        &'node self,
        input: CollectionInput<'node>,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
    ) -> Element<'node, SteamCollectionsMessage> {
        let filtered = (self.filtered.presence() == Presence::Listed).then(|| {
            self.filtered
                .view(config, clock, placement)
                .map(SteamCollectionsMessage::Filtered)
        });
        let headers = self
            .hand_picked
            .iter()
            .map(|(collection_id, group)| {
                let collection_id = collection_id.clone();
                group
                    .view(input, config, clock, placement)
                    .map(move |message| {
                        SteamCollectionsMessage::HandPicked(collection_id.clone(), message)
                    })
            })
            .chain(filtered);
        match placement {
            DrawPlacement::PanelItem | DrawPlacement::Handle(_) => Row::with_children(headers)
                .align_y(Alignment::Center)
                .into(),
            DrawPlacement::IndicatorRow(_) | DrawPlacement::GroupRow(_) => {
                Column::with_children(headers).into()
            }
        }
    }

    pub fn update(
        &mut self,
        message: SteamCollectionsMessage,
        library: &SteamLibraryReading,
        clock: Clock,
    ) -> NodeAction<SteamCollectionsMessage> {
        match message {
            SteamCollectionsMessage::Collections(delivery) => {
                self.collections.receive(delivery, clock);
                self.reconciled_collections(library)
            }
            SteamCollectionsMessage::HandPicked(collection_id, message) => {
                match self.hand_picked.get_mut(&collection_id) {
                    Some(group) => collection_action(collection_id, group.update(message)),
                    None => NodeAction::None,
                }
            }
            SteamCollectionsMessage::Filtered(message) => self
                .filtered
                .update(message)
                .map(SteamCollectionsMessage::Filtered),
            SteamCollectionsMessage::Shared(shared) => {
                self.stored.update(&shared);
                let filtered = self
                    .filtered
                    .update(FilteredCollectionsMessage::State(shared.clone()))
                    .map(SteamCollectionsMessage::Filtered);
                self.hand_picked
                    .iter_mut()
                    .map(|(collection_id, group)| {
                        collection_action(
                            collection_id.clone(),
                            group.update(HandPickedCollectionMessage::State(shared.clone())),
                        )
                    })
                    .chain([filtered])
                    .collect()
            }
        }
    }

    pub fn subscription(&self) -> Subscription<SteamCollectionsMessage> {
        source_subscription(SteamCollectionsSource).map(SteamCollectionsMessage::Collections)
    }
}
