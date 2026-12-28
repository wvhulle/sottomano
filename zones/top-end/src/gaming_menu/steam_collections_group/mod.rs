mod collection_game;
mod filtered_collection;
pub mod filtered_collections;
pub mod hand_picked_collection;

use sottomano_panel_nodes::group_indicators::node_tree::settle_discovered_groups;
use sottomano_surfaces::{
    indicator_group_key::NodeName, menu_handles::menu_group_keys::GamingGroupKey,
};
use sottomano_system_readings::{
    steam_client_files::steam_collections::{CollectionMembership, SteamCollection},
    theme_icons::icon_requests::IconRequest,
};

use self::hand_picked_collection::HandPickedCollection;
use super::{
    GamingMenu, GamingReadings,
    steam_library_entries::{LibraryEntry, library_entries, steam_game_icon_request},
};

struct InstalledMembers<'library> {
    collection: &'library SteamCollection,
    members: Vec<LibraryEntry<'library>>,
}

fn installed_collections(readings: &GamingReadings) -> Vec<InstalledMembers<'_>> {
    let Some(library_usage) = readings.library_usage.get() else {
        return Vec::new();
    };
    readings
        .collections
        .get()
        .into_iter()
        .flat_map(|collections| &collections.collections)
        .filter_map(|collection| {
            let CollectionMembership::HandPicked(app_ids) = &collection.membership else {
                return None;
            };
            let members: Vec<LibraryEntry<'_>> = library_entries(library_usage)
                .filter(|entry| app_ids.contains(&entry.installed_app.app_id))
                .collect();
            (!members.is_empty()).then_some(InstalledMembers {
                collection,
                members,
            })
        })
        .collect()
}

pub(super) fn collection_icon_requests(readings: &GamingReadings) -> Vec<IconRequest> {
    installed_collections(readings)
        .into_iter()
        .flat_map(|installed| installed.members)
        .map(|member| steam_game_icon_request(member.installed_app.app_id))
        .collect()
}

impl GamingMenu {
    pub(super) fn settle_collections(&mut self, readings: &GamingReadings) -> Vec<GamingGroupKey> {
        settle_discovered_groups(
            &mut self.groups,
            |key| matches!(key, GamingGroupKey::SteamCollection(_)),
            installed_collections(readings)
                .into_iter()
                .map(|installed| {
                    let collection = installed.collection;
                    let collection_id = collection.collection_id.clone();
                    (
                        GamingGroupKey::SteamCollection(collection_id.clone()),
                        move || {
                            let name = NodeName::Named(collection.name.clone().into());
                            Box::new(HandPickedCollection::new(collection_id, name)) as Box<_>
                        },
                    )
                }),
        )
    }
}
