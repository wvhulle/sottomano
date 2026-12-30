use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use iced::Subscription;
use sottomano_compositor_model::program_launches::ProgramLaunch;
use sottomano_panel_nodes::group_indicators::node_tree::{
    ChildEvent, DrawPlacement, GroupHeadline, GroupNode, GroupState, IndicatorNode,
    KeyedChildEvent, KeyedGroupMessage, NodeAction, NodeGestures, NodeStateMessage,
    group_state_changed, panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{icon_glyph::IconGlyph, simple_icons::SimpleIcon},
    indicator_group_key::NodeName,
    indicator_keys::steam_game_indicators::SteamGameIndicatorKey,
    menu_handles::menu_group_keys::GamingGroupKey,
};
use sottomano_system_commands::steam_client_pages::SteamClientPage;
use sottomano_system_readings::{
    Source,
    steam_client_files::{
        protondb_compatibility_summary::{ProtonDbCompatibility, ProtonDbCompatibilitySource},
        steam_log_lines::SteamAppId,
    },
};
use sottomano_toml_config::Config;

use super::{
    super::steam_library_entries::steam_game_icon_request, RunningGameActivity, game_activities,
    game_processes::GameProcesses, install_size::InstallSize, protondb_rating::ProtonDbRating,
    running_activity, running_game::RunningGame, steam_pages::SteamPageLink,
};
use crate::gaming_menu::{GamingInput, GamingMenu, menu_routing::GamingMenuMessage};

pub struct SteamGame {
    pub app_id: SteamAppId,
    pub name: NodeName,
    pub indicators: BTreeMap<SteamGameIndicatorKey, Box<dyn IndicatorNode<SteamGame>>>,
    pub state: GroupState,
}

#[derive(Debug, Clone)]
pub enum SteamGameIndicatorMessage {
    Compatibility(
        Result<ProtonDbCompatibility, <ProtonDbCompatibilitySource as Source>::SourceError>,
    ),
    OpenPage(SteamClientPage),
}

#[derive(Debug, Clone)]
pub enum SteamGameMessage {
    Indicator(KeyedChildEvent<SteamGameIndicatorKey, SteamGameIndicatorMessage>),
    State(NodeStateMessage),
}

impl From<KeyedChildEvent<SteamGameIndicatorKey, SteamGameIndicatorMessage>> for SteamGameMessage {
    fn from(event: KeyedChildEvent<SteamGameIndicatorKey, SteamGameIndicatorMessage>) -> Self {
        SteamGameMessage::Indicator(event)
    }
}

impl From<NodeStateMessage> for SteamGameMessage {
    fn from(message: NodeStateMessage) -> Self {
        SteamGameMessage::State(message)
    }
}

impl Index<SteamGameIndicatorKey> for SteamGame {
    type Output = dyn IndicatorNode<SteamGame>;

    fn index(&self, key: SteamGameIndicatorKey) -> &Self::Output {
        self.indicators[&key].as_ref()
    }
}

impl PanelNode for SteamGame {
    type ChildKey = SteamGameIndicatorKey;
    type Child = dyn IndicatorNode<SteamGame>;
    type ChildMessage = SteamGameIndicatorMessage;
    type ChildInput<'parent> = RunningGameActivity<'parent>;
    type Message = SteamGameMessage;

    fn child_keys(&self) -> impl Iterator<Item = SteamGameIndicatorKey> {
        self.indicators.keys().copied()
    }
}

impl Display for SteamGame {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        self.name.fmt(formatter)
    }
}

impl SteamGame {
    pub(crate) fn listed_indicators(
        app_id: SteamAppId,
    ) -> BTreeMap<SteamGameIndicatorKey, Box<dyn IndicatorNode<SteamGame>>> {
        let indicators: [(SteamGameIndicatorKey, Box<dyn IndicatorNode<SteamGame>>); 6] = [
            (
                SteamGameIndicatorKey::RunningGame,
                Box::new(RunningGame::default()),
            ),
            (
                SteamGameIndicatorKey::Processes,
                Box::new(GameProcesses::default()),
            ),
            (
                SteamGameIndicatorKey::InstallSize,
                Box::new(InstallSize::default()),
            ),
            (
                SteamGameIndicatorKey::ProtonDb,
                Box::new(ProtonDbRating::from(app_id)),
            ),
            (
                SteamGameIndicatorKey::ControllerConfig,
                Box::new(SteamPageLink::controller_config(app_id)),
            ),
            (
                SteamGameIndicatorKey::StorePage,
                Box::new(SteamPageLink::store_page(app_id)),
            ),
        ];
        BTreeMap::from(indicators)
    }

    #[must_use]
    pub fn new(app_id: SteamAppId, name: NodeName) -> Self {
        let state = GroupState::default();
        Self {
            app_id,
            name,
            indicators: Self::listed_indicators(app_id),
            state,
        }
    }
}

impl SteamGame {
    pub(crate) fn discovered_glyph() -> IconGlyph {
        SimpleIcon::Steam.into()
    }
}

impl GroupNode for SteamGame {
    type Parent = GamingMenu;

    fn group_state(&self) -> &GroupState {
        &self.state
    }

    fn child_input<'node>(&'node self, input: GamingInput<'node>) -> RunningGameActivity<'node> {
        running_activity(input.readings, self.app_id)
    }

    fn node_glyph(&self) -> IconGlyph {
        Self::discovered_glyph()
    }

    fn headline<'node>(
        &'node self,
        input: GamingInput<'node>,
        config: &'node Config,
        clock: Clock,
        _placement: DrawPlacement,
    ) -> GroupHeadline<'node, Self::Message> {
        let activity = running_activity(input.readings, self.app_id);
        let icon_catalog = input.icon_catalog;
        GroupHeadline {
            title: self.to_string(),
            icon: icon_catalog
                .drawable_icon(&steam_game_icon_request(self.app_id))
                .view(config.theme.font.icon_size_px, config),
            value: self[SteamGameIndicatorKey::RunningGame].headline_value(
                SteamGameIndicatorKey::RunningGame,
                activity,
                config,
                clock,
            ),
            gestures: NodeGestures::default(),
        }
    }

    fn update(
        &mut self,
        group_key: &GamingGroupKey,
        message: SteamGameMessage,
        input: GamingInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<SteamGameMessage> {
        let activity = running_activity(input.readings, self.app_id);
        match message {
            SteamGameMessage::Indicator(KeyedChildEvent {
                event: ChildEvent::Node(SteamGameIndicatorMessage::OpenPage(page)),
                ..
            }) => ProgramLaunch::from(page).into(),
            SteamGameMessage::Indicator(KeyedChildEvent { key, event }) => Self::update_indicator(
                &mut self.indicators,
                KeyedChildEvent { key, event },
                activity,
                group_key,
                &self.state,
                config,
                clock,
            ),
            SteamGameMessage::State(message) => {
                group_state_changed(&mut self.indicators, message, group_key, &mut self.state)
            }
        }
    }

    fn subscription(
        &self,
        input: GamingInput<'_>,
        config: &Config,
    ) -> Subscription<SteamGameMessage> {
        let activity = running_activity(input.readings, self.app_id);
        self.indicator_subscriptions(activity, &self.state, config)
    }

    fn parent_reading_changed(
        &mut self,
        _group_key: &GamingGroupKey,
        input: GamingInput<'_>,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<SteamGameMessage> {
        let activities = game_activities(input.readings);
        let names = NodeName::numbered_namesakes(
            activities
                .iter()
                .map(|activity| activity.installed_game.installed_app.name.clone()),
        );
        activities
            .iter()
            .zip(names)
            .filter(|(activity, _name)| activity.installed_game.installed_app.app_id == self.app_id)
            .for_each(|(_activity, name)| self.name = name);
        NodeAction::None
    }
}

impl From<KeyedGroupMessage<GamingGroupKey, SteamGameMessage>> for GamingMenuMessage {
    fn from(keyed: KeyedGroupMessage<GamingGroupKey, SteamGameMessage>) -> Self {
        let GamingGroupKey::SteamGame(app_id) = keyed.key else {
            unreachable!("only a running game sends game messages")
        };
        GamingMenuMessage::SteamGame(app_id, keyed.message)
    }
}

impl TryFrom<GamingMenuMessage> for SteamGameMessage {
    type Error = GamingMenuMessage;

    fn try_from(message: GamingMenuMessage) -> Result<Self, GamingMenuMessage> {
        match message {
            GamingMenuMessage::SteamGame(_app_id, message) => Ok(message),
            other => Err(other),
        }
    }
}
