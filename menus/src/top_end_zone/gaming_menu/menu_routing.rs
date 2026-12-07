use corredo::popovers::MenuRowLayout;
use iced::{
    Alignment, Element, Subscription, Task,
    widget::{Column, Row},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::IndicatorKey,
    icon_catalog::drawable_icon_catalog::IconCatalog,
    indicator_group_identity::{IndicatorGroupFamily, NodeName},
};
use sottomano_toml_config::Config;

use super::{
    GamingMenu,
    gamepad_group::{GamepadGroup, GamepadMessage},
    steam_downloads_group::SteamDownloadsMessage,
    steam_games_group::{SteamGamesInput, SteamGamesMessage},
};
use crate::group_indicators::node_tree::{
    CascadeGroup, NodeAction, NodeCard, NodePlace, NodeStateMessage, PanelNode, Presence,
};

#[derive(Debug, Clone)]
pub enum GamingMenuMessage {
    Gamepad(GamepadMessage),
    SteamDownloads(SteamDownloadsMessage),
    SteamGames(SteamGamesMessage),
    Shared(NodeStateMessage),
}

#[derive(Clone, Copy)]
pub struct GamingMenuInput<'input> {
    pub icon_catalog: &'input IconCatalog,
    pub place: NodePlace,
}

impl GamingMenu {
    pub fn load(&self) -> Task<GamingMenuMessage> {
        GamepadGroup::load().map(GamingMenuMessage::Gamepad)
    }

    #[must_use]
    pub fn card(&self, key: &IndicatorKey, config: &Config, clock: Clock) -> NodeCard {
        match key.group.family {
            IndicatorGroupFamily::Gamepad => self.gamepad_group.card(key, config, clock),
            IndicatorGroupFamily::SteamDownloads => self
                .steam_downloads_group
                .card(config, &NodeName::Named(key.name.clone())),
            IndicatorGroupFamily::SteamGame | IndicatorGroupFamily::SteamTools => {
                self.steam_games_group.card(key, config)
            }
            _ => NodeCard::default(),
        }
    }
}

impl PanelNode for GamingMenu {
    type Message = GamingMenuMessage;
    type Input<'input> = GamingMenuInput<'input>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        input: GamingMenuInput<'node>,
    ) -> Element<'node, GamingMenuMessage> {
        let place = match input.place {
            NodePlace::MenuRow(layout) => NodePlace::MenuHeader(layout),
            other_place => other_place,
        };
        let downloads = match self.steam_downloads_group.presence() {
            Presence::Listed => vec![
                self.steam_downloads_group
                    .view(config, clock, place)
                    .map(GamingMenuMessage::SteamDownloads),
            ],
            Presence::Unlisted => Vec::new(),
        };
        let groups: Vec<Element<'node, GamingMenuMessage>> = [self
            .gamepad_group
            .view(config, clock, place)
            .map(GamingMenuMessage::Gamepad)]
        .into_iter()
        .chain(downloads)
        .chain([self
            .steam_games_group
            .view(
                config,
                clock,
                SteamGamesInput {
                    icon_catalog: input.icon_catalog,
                    place,
                },
            )
            .map(GamingMenuMessage::SteamGames)])
        .collect();
        match input.place {
            NodePlace::PanelItem | NodePlace::Handle(_) => {
                Row::with_children(groups).align_y(Alignment::Center).into()
            }
            NodePlace::MenuRow(_) | NodePlace::MenuHeader(_) => {
                Column::with_children(groups).into()
            }
        }
    }

    fn update(
        &mut self,
        message: GamingMenuMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<GamingMenuMessage> {
        match message {
            GamingMenuMessage::Gamepad(message) => self
                .gamepad_group
                .update(message, config, clock)
                .map(GamingMenuMessage::Gamepad),
            GamingMenuMessage::SteamDownloads(message) => self
                .steam_downloads_group
                .update(message, config, clock)
                .map(GamingMenuMessage::SteamDownloads),
            GamingMenuMessage::SteamGames(message) => self
                .steam_games_group
                .update(message, config, clock)
                .map(GamingMenuMessage::SteamGames),
            GamingMenuMessage::Shared(shared) => NodeAction::Batch(vec![
                self.gamepad_group
                    .update(GamepadMessage::Shared(shared.clone()), config, clock)
                    .map(GamingMenuMessage::Gamepad),
                self.steam_downloads_group
                    .update(SteamDownloadsMessage::State(shared.clone()), config, clock)
                    .map(GamingMenuMessage::SteamDownloads),
                self.steam_games_group
                    .update(SteamGamesMessage::Shared(shared), config, clock)
                    .map(GamingMenuMessage::SteamGames),
            ]),
        }
    }

    fn subscription(&self, config: &Config) -> Subscription<GamingMenuMessage> {
        Subscription::batch([
            self.gamepad_group
                .subscription(config)
                .map(GamingMenuMessage::Gamepad),
            self.steam_downloads_group
                .subscription(config)
                .map(GamingMenuMessage::SteamDownloads),
            self.steam_games_group
                .subscription(config)
                .map(GamingMenuMessage::SteamGames),
        ])
    }
}

impl GamingMenu {
    pub fn cascade_groups<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
        icon_catalog: &'node IconCatalog,
    ) -> Vec<CascadeGroup<'node, GamingMenuMessage>> {
        let downloads = match self.steam_downloads_group.presence() {
            Presence::Listed => vec![
                CascadeGroup {
                    identity: self.steam_downloads_group.state.identity.clone(),
                    header: self.steam_downloads_group.view(
                        config,
                        clock,
                        NodePlace::MenuHeader(layout),
                    ),
                    rows: self.steam_downloads_group.rows_view(config, clock, layout),
                }
                .map(GamingMenuMessage::SteamDownloads),
            ],
            Presence::Unlisted => Vec::new(),
        };
        self.gamepad_group
            .cascade_groups(config, clock, layout)
            .into_iter()
            .map(|group| group.map(GamingMenuMessage::Gamepad))
            .chain(downloads)
            .chain(
                self.steam_games_group
                    .cascade_groups(config, clock, icon_catalog, layout)
                    .into_iter()
                    .map(|group| group.map(GamingMenuMessage::SteamGames)),
            )
            .collect()
    }
}
