use std::{
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::popovers::{MenuItem, MenuRowLayout};
use iced::{Element, Subscription};
use sottomano_compositor_model::program_launches::ProgramLaunch;
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardOffer, ChildEvent, ChildNodes, DrawPlacement, GroupHeadline, GroupState, IndicatorNode,
    KeyedChildEvent, NodeAction, NodeGestures, NodeStateMessage, panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    icon_catalog::drawable_icon_catalog::IconCatalog,
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupKey, NodeName},
    indicator_keys::steam_game_indicators::SteamGameIndicatorKey,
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
    super::steam_library_entries::steam_game_icon_request, RunningGameActivity,
    game_processes::GameProcesses, install_size::InstallSize, protondb_rating::ProtonDbRating,
    running_game::RunningGame, steam_pages::SteamPageLink,
};

pub struct SteamGame {
    pub app_id: SteamAppId,
    pub name: NodeName,
    pub indicators: ChildNodes<SteamGame>,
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
        &self.indicators[key]
    }
}

impl PanelNode for SteamGame {
    type ChildKey = SteamGameIndicatorKey;
    type Child = dyn IndicatorNode<SteamGame>;
    type ChildMessage = SteamGameIndicatorMessage;
    type ChildInput<'parent> = RunningGameActivity<'parent>;
    type Message = SteamGameMessage;

    fn child_keys(&self) -> impl Iterator<Item = SteamGameIndicatorKey> {
        self.indicators.entries.keys().copied()
    }
}

impl Display for SteamGame {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        self.name.fmt(formatter)
    }
}

impl SteamGame {
    #[must_use]
    pub fn new(app_id: SteamAppId, name: NodeName) -> Self {
        let state = GroupState::from(IndicatorGroupKey::durable(
            IndicatorGroupFamily::SteamGame,
            app_id.number.to_string(),
        ));
        Self {
            app_id,
            name,
            indicators: ChildNodes::default()
                .quiet(
                    &state,
                    SteamGameIndicatorKey::RunningGame,
                    RunningGame::default(),
                )
                .quiet(
                    &state,
                    SteamGameIndicatorKey::Processes,
                    GameProcesses::default(),
                )
                .quiet(
                    &state,
                    SteamGameIndicatorKey::InstallSize,
                    InstallSize::default(),
                )
                .quiet(
                    &state,
                    SteamGameIndicatorKey::ProtonDb,
                    ProtonDbRating::from(app_id),
                )
                .quiet(
                    &state,
                    SteamGameIndicatorKey::ControllerConfig,
                    SteamPageLink::controller_config(app_id),
                )
                .quiet(
                    &state,
                    SteamGameIndicatorKey::StorePage,
                    SteamPageLink::store_page(app_id),
                ),
            state,
        }
    }

    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        activity: RunningGameActivity<'node>,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, SteamGameMessage>> {
        self.indicators
            .menu_rows(activity, &self.state, config, clock, layout)
    }

    #[must_use]
    pub fn view<'node>(
        &'node self,
        activity: RunningGameActivity<'node>,
        icon_catalog: &IconCatalog,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
    ) -> Element<'node, SteamGameMessage> {
        self.indicators.group_view(
            GroupHeadline {
                title: self.to_string(),
                icon: icon_catalog
                    .drawable_icon(&steam_game_icon_request(self.app_id))
                    .view(config.theme.font.icon_size_px, config),
                value: self.indicators.value(
                    SteamGameIndicatorKey::RunningGame,
                    activity,
                    config,
                    clock,
                ),
                gestures: NodeGestures::default(),
            },
            activity,
            &self.state,
            config,
            clock,
            placement,
        )
    }

    #[must_use]
    pub fn card(
        &self,
        activity: RunningGameActivity<'_>,
        row: &NodeName,
        config: &Config,
        clock: Clock,
    ) -> CardOffer {
        self.indicators.named_card(row, activity, config, clock)
    }

    pub fn state_changed(&mut self, message: NodeStateMessage) -> NodeAction<SteamGameMessage> {
        self.indicators.state_changed(message, &mut self.state)
    }

    pub fn update(
        &mut self,
        message: SteamGameMessage,
        activity: RunningGameActivity<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<SteamGameMessage> {
        match message {
            SteamGameMessage::Indicator(KeyedChildEvent {
                event: ChildEvent::Node(SteamGameIndicatorMessage::OpenPage(page)),
                ..
            }) => ProgramLaunch::from(page).into(),
            SteamGameMessage::Indicator(KeyedChildEvent { key, event }) => {
                self.indicators
                    .update(key, event, activity, &self.state, config, clock)
            }
            SteamGameMessage::State(message) => self.state_changed(message),
        }
    }

    pub fn subscription(
        &self,
        activity: RunningGameActivity<'_>,
        config: &Config,
    ) -> Subscription<SteamGameMessage> {
        self.indicators.subscription(activity, &self.state, config)
    }
}
