use sottomano_surfaces::{
    background_runtime::clock::Clock,
    menu_handles::{menu_labels::MenuLabel, zone_menu_keys::TopEndMenuKey},
};
pub mod gamepad_group;
pub mod menu_routing;
pub mod steam_collections_group;
pub mod steam_downloads_group;
pub mod steam_games_group;
mod steam_library_entries;

use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use sottomano_panel_nodes::{
    group_indicators::node_tree::{BusLink, MenuGroup, RestoredStates, panel_node::PanelNode},
    group_menus::group_menu_view::{MenuHandleBadge, MenuHandleIcon},
};
use sottomano_surfaces::{
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::latest_source_value::LatestSourceValue,
    icon_catalog::drawable_icon_catalog::{IconCatalog, IconLookup},
    menu_handles::menu_group_keys::GamingGroupKey,
};
use sottomano_system_readings::{
    steam_client_files::{
        running_steam_games::RunningSteamGamesSource, steam_collections::SteamCollectionsSource,
    },
    system_protocol_clients::dbus_desktop_buses::{SessionBus, SystemBus},
    theme_icons::icon_requests::IconRequest,
};

use self::{
    gamepad_group::{DiscoveryGroup, GamepadState},
    menu_routing::GamingMenuMessage,
    steam_collections_group::{
        collection_icon_requests, filtered_collections::FilteredCollections,
    },
    steam_downloads_group::{
        ContentActivityReading, SteamDownloadActivity, SteamDownloadsGroup, download_activity,
    },
    steam_games_group::SteamTools,
    steam_library_entries::{SteamLibraryReading, steam_game_icon_request},
};

#[derive(Default)]
pub struct GamingReadings {
    pub gamepad_state: GamepadState,
    pub content_activity: ContentActivityReading,
    pub running_games: LatestSourceValue<RunningSteamGamesSource>,
    pub library_usage: SteamLibraryReading,
    pub collections: LatestSourceValue<SteamCollectionsSource>,
}

pub struct GamingMenu {
    pub session_bus: BusLink<SessionBus>,
    pub system_bus: BusLink<SystemBus>,
    pub stored: RestoredStates,
    pub groups: BTreeMap<GamingGroupKey, Box<dyn MenuGroup<GamingMenu>>>,
}

#[derive(Clone, Copy)]
pub struct GamingInput<'menu> {
    pub readings: &'menu GamingReadings,
    pub icon_catalog: &'menu IconCatalog,
}

impl Default for GamingMenu {
    fn default() -> Self {
        let groups: [(GamingGroupKey, Box<dyn MenuGroup<GamingMenu>>); 4] = [
            (
                GamingGroupKey::ControllerDiscovery,
                Box::<DiscoveryGroup>::default(),
            ),
            (
                GamingGroupKey::SteamDownloads,
                Box::<SteamDownloadsGroup>::default(),
            ),
            (GamingGroupKey::SteamTools, Box::<SteamTools>::default()),
            (
                GamingGroupKey::FilteredCollections,
                Box::<FilteredCollections>::default(),
            ),
        ];
        Self {
            session_bus: BusLink::default(),
            system_bus: BusLink::default(),
            stored: RestoredStates::default(),
            groups: BTreeMap::from(groups),
        }
    }
}

impl GamingReadings {
    #[must_use]
    pub fn icon_requests(&self) -> Vec<IconRequest> {
        self.running_games
            .get()
            .into_iter()
            .flat_map(|running| running.games.iter())
            .map(|running_game| steam_game_icon_request(running_game.app_id))
            .chain(collection_icon_requests(self))
            .collect()
    }

    pub fn receive(&mut self, message: &GamingMenuMessage, clock: Clock) {
        match message {
            GamingMenuMessage::SteerProperty(reading) => {
                self.gamepad_state.receive_property(reading.clone(), clock);
            }
            GamingMenuMessage::ContentActivity(delivery) => {
                self.content_activity.receive(delivery.clone(), clock);
            }
            GamingMenuMessage::RunningGames(delivery) => {
                self.running_games.receive(delivery.clone(), clock);
            }
            GamingMenuMessage::LibraryUsage(delivery) => {
                self.library_usage.receive(delivery.clone(), clock);
            }
            GamingMenuMessage::Collections(delivery) => {
                self.collections.receive(delivery.clone(), clock);
            }
            GamingMenuMessage::Controller(..)
            | GamingMenuMessage::ControllerDiscovery(_)
            | GamingMenuMessage::SteamDownloads(_)
            | GamingMenuMessage::SteamGame(..)
            | GamingMenuMessage::SteamTools(_)
            | GamingMenuMessage::SteamCollection(..)
            | GamingMenuMessage::FilteredCollections(_)
            | GamingMenuMessage::Shared(_) => {}
        }
    }
}

impl Index<GamingGroupKey> for GamingMenu {
    type Output = dyn MenuGroup<GamingMenu>;

    fn index(&self, key: GamingGroupKey) -> &Self::Output {
        self.groups[&key].as_ref()
    }
}

impl Display for GamingMenu {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(MenuLabel::from(TopEndMenuKey::Gaming).title)
    }
}

impl PanelNode for GamingMenu {
    type ChildKey = GamingGroupKey;
    type Child = dyn MenuGroup<GamingMenu>;
    type ChildMessage = GamingMenuMessage;
    type ChildInput<'parent> = GamingInput<'parent>;
    type Message = GamingMenuMessage;

    fn child_keys(&self) -> impl Iterator<Item = GamingGroupKey> {
        self.groups.keys().cloned()
    }
}
