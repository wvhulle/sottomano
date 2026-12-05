use iced::{Subscription, Task};
use sottomano_surfaces::background_runtime::clock::Clock;
use sottomano_toml_config::{
    Config, panel_menus::gaming_menu::gamepad_bindings::GamepadBindingsConfig,
};

use super::{
    GamingMenu,
    gamepad_group::{GamepadGroup, GamepadInteraction, GamepadMessage},
    steam_downloads_group::{
        SteamDownloadsGroup, SteamDownloadsInteraction, SteamDownloadsMessage,
    },
    steam_games_group::{SteamGamesGroup, SteamGamesInteraction, SteamGamesMessage},
};
use crate::{
    group_indicators::indicator_group_interaction::IndicatorGroupInteraction,
    panel_menus::{
        menu_routing::{PanelMenusInteraction, PanelMenusMessage},
        menu_update::{MenuUpdate, ShellRequest},
    },
};

#[derive(Debug)]
pub enum GamingMenuMessage {
    Gamepad(GamepadMessage),
    SteamDownloads(SteamDownloadsMessage),
    SteamGames(SteamGamesMessage),
}

#[derive(Debug, Clone, Copy)]
pub enum GamingMenuInteraction {
    Gamepad(GamepadInteraction),
    SteamDownloads(SteamDownloadsInteraction),
    SteamGames(SteamGamesInteraction),
}

impl GamingMenu {
    pub fn update(
        &mut self,
        message: GamingMenuMessage,
        clock: Clock,
        gamepad_bindings: &GamepadBindingsConfig,
    ) -> MenuUpdate<GamingMenuMessage> {
        match message {
            GamingMenuMessage::Gamepad(delivery) => {
                MenuUpdate::from(self.gamepad_group.update(delivery, gamepad_bindings))
                    .map(GamingMenuMessage::Gamepad)
            }
            GamingMenuMessage::SteamDownloads(delivery) => {
                MenuUpdate::from(self.steam_downloads_group.update(delivery, clock))
                    .map(GamingMenuMessage::SteamDownloads)
            }
            GamingMenuMessage::SteamGames(delivery) => {
                MenuUpdate::from(self.steam_games_group.update(delivery, clock))
                    .map(GamingMenuMessage::SteamGames)
                    .with_request(ShellRequest::RequestIcons)
            }
        }
    }

    pub fn interact(
        &mut self,
        interaction: GamingMenuInteraction,
        config: &Config,
        clock: Clock,
    ) -> MenuUpdate<GamingMenuMessage> {
        match interaction {
            GamingMenuInteraction::Gamepad(interaction) => {
                MenuUpdate::from(self.gamepad_group.interact(interaction))
                    .map(GamingMenuMessage::Gamepad)
            }
            GamingMenuInteraction::SteamDownloads(interaction) => {
                MenuUpdate::from(self.steam_downloads_group.interact(interaction))
                    .map(GamingMenuMessage::SteamDownloads)
            }
            GamingMenuInteraction::SteamGames(interaction) => {
                MenuUpdate::from(self.steam_games_group.interact(interaction, config, clock))
                    .map(GamingMenuMessage::SteamGames)
            }
        }
    }

    pub fn load(&self) -> Task<GamingMenuMessage> {
        Task::batch([GamepadGroup::load().map(GamingMenuMessage::Gamepad)])
    }

    pub fn subscription(
        &self,
        gamepad_bindings: &GamepadBindingsConfig,
    ) -> Subscription<GamingMenuMessage> {
        Subscription::batch([
            self.gamepad_group
                .subscription(gamepad_bindings)
                .map(GamingMenuMessage::Gamepad),
            SteamDownloadsGroup::subscription().map(GamingMenuMessage::SteamDownloads),
            SteamGamesGroup::subscription().map(GamingMenuMessage::SteamGames),
        ])
    }
}

impl From<GamingMenuInteraction> for IndicatorGroupInteraction {
    fn from(interaction: GamingMenuInteraction) -> Self {
        IndicatorGroupInteraction::from(PanelMenusInteraction::Gaming(interaction))
    }
}

impl From<GamepadInteraction> for IndicatorGroupInteraction {
    fn from(interaction: GamepadInteraction) -> Self {
        IndicatorGroupInteraction::from(GamingMenuInteraction::Gamepad(interaction))
    }
}

impl From<SteamDownloadsInteraction> for IndicatorGroupInteraction {
    fn from(interaction: SteamDownloadsInteraction) -> Self {
        IndicatorGroupInteraction::from(GamingMenuInteraction::SteamDownloads(interaction))
    }
}

impl From<SteamGamesInteraction> for IndicatorGroupInteraction {
    fn from(interaction: SteamGamesInteraction) -> Self {
        IndicatorGroupInteraction::from(GamingMenuInteraction::SteamGames(interaction))
    }
}

impl From<GamepadMessage> for PanelMenusMessage {
    fn from(message: GamepadMessage) -> Self {
        PanelMenusMessage::Gaming(GamingMenuMessage::Gamepad(message))
    }
}

impl From<SteamDownloadsMessage> for PanelMenusMessage {
    fn from(message: SteamDownloadsMessage) -> Self {
        PanelMenusMessage::Gaming(GamingMenuMessage::SteamDownloads(message))
    }
}

impl From<SteamGamesMessage> for PanelMenusMessage {
    fn from(message: SteamGamesMessage) -> Self {
        PanelMenusMessage::Gaming(GamingMenuMessage::SteamGames(message))
    }
}
