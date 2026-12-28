use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use sottomano_panel_nodes::group_indicators::node_tree::{
    BusLink, MenuGroup, RestoredStates, panel_node::PanelNode,
};
use sottomano_surfaces::{
    hover_cards::latest_source_value::LatestSourceValue,
    menu_handles::{
        menu_group_keys::HomeGroupKey, menu_labels::MenuLabel, zone_menu_keys::TopEndMenuKey,
    },
};
use sottomano_system_readings::{
    home_assistant_entities::{HomeAssistantLogin, LabelledHomeSource},
    system_protocol_clients::dbus_desktop_buses::SystemBus,
};
use sottomano_toml_config::{Config, secrets::StoredSecret};

use self::{
    home_assistant_group::{HomeServerGroup, SetupGap},
    menu_routing::HomeMenuMessage,
};

pub mod home_assistant_group;
pub mod menu_routing;

pub struct HomeMenu {
    pub access_token: StoredSecret,
    pub home: LatestSourceValue<LabelledHomeSource>,
    pub system_bus: BusLink<SystemBus>,
    pub stored: RestoredStates,
    pub groups: BTreeMap<HomeGroupKey, Box<dyn MenuGroup<HomeMenu>>>,
}

#[derive(Clone, Copy)]
pub struct HomeInput<'menu> {
    pub home: &'menu LatestSourceValue<LabelledHomeSource>,
    pub access_token: &'menu StoredSecret,
}

impl HomeInput<'_> {
    pub fn login(self, config: &Config) -> Result<HomeAssistantLogin, Vec<SetupGap>> {
        let server_config = &config.panel_menus.home.home_assistant;
        let server_url = server_config.configured_server_url();
        let setup_gaps: Vec<SetupGap> = [
            server_url.is_none().then_some(SetupGap::ServerUrlUnset),
            (*self.access_token == StoredSecret::Absent).then_some(SetupGap::AccessTokenMissing),
        ]
        .into_iter()
        .flatten()
        .collect();
        let Some(server_url) = server_url else {
            return Err(setup_gaps);
        };
        let StoredSecret::Present(access_token) = self.access_token else {
            return Err(setup_gaps);
        };
        Ok(HomeAssistantLogin {
            server_url: server_url.to_owned(),
            label: server_config.label.clone(),
            access_token: access_token.clone(),
        })
    }
}

impl HomeMenu {
    #[must_use]
    pub fn new(access_token: StoredSecret) -> Self {
        let groups: [(HomeGroupKey, Box<dyn MenuGroup<HomeMenu>>); 1] =
            [(HomeGroupKey::Server, Box::<HomeServerGroup>::default())];
        Self {
            home: LatestSourceValue::keyed_by_secret(&access_token),
            access_token,
            system_bus: BusLink::default(),
            stored: RestoredStates::default(),
            groups: BTreeMap::from(groups),
        }
    }

    #[must_use]
    pub fn input(&self) -> HomeInput<'_> {
        HomeInput {
            home: &self.home,
            access_token: &self.access_token,
        }
    }
}

impl Index<HomeGroupKey> for HomeMenu {
    type Output = dyn MenuGroup<HomeMenu>;

    fn index(&self, key: HomeGroupKey) -> &Self::Output {
        self.groups[&key].as_ref()
    }
}

impl Display for HomeMenu {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(MenuLabel::from(TopEndMenuKey::Home).title)
    }
}

impl PanelNode for HomeMenu {
    type ChildKey = HomeGroupKey;
    type Child = dyn MenuGroup<HomeMenu>;
    type ChildMessage = HomeMenuMessage;
    type ChildInput<'parent> = HomeInput<'parent>;
    type Message = HomeMenuMessage;

    fn child_keys(&self) -> impl Iterator<Item = HomeGroupKey> {
        self.groups.keys().cloned()
    }
}
