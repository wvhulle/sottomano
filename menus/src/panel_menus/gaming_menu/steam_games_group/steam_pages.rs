use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        MouseGesture,
        hover_card_body::{Section, dictionary_table},
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::NodeName,
};
use sottomano_system_commands::steam_client_pages::SteamClientPage;
use sottomano_system_readings::steam_client_files::steam_log_lines::SteamAppId;
use sottomano_toml_config::Config;

use super::{SteamGamesInteraction, SteamGamesMessage};
use crate::group_indicators::{
    indicator_drawing::NodeIcon,
    panel_node::{Held, Indicator, PanelNode, Press},
};

const PCGAMINGWIKI_APPID_REDIRECT: &str = "https://www.pcgamingwiki.com/api/appid.php";
pub struct SteamPageLink {
    pub name: &'static str,
    pub glyph: Phosphor,
    pub page: SteamClientPage,
    pub does: &'static str,
}

impl SteamPageLink {
    pub(super) fn launch(app_id: SteamAppId) -> Self {
        Self {
            name: "Launch",
            glyph: Phosphor::Play(Weight::Regular),
            page: SteamClientPage::GameLaunch(app_id),
            does: "launch this game through Steam",
        }
    }

    pub(super) fn controller_config(app_id: SteamAppId) -> Self {
        Self {
            name: "Controller config",
            glyph: Phosphor::GameController(Weight::Regular),
            page: SteamClientPage::ControllerConfiguration(app_id),
            does: "open Steam's controller configuration for this game",
        }
    }

    pub(super) fn store_page(app_id: SteamAppId) -> Self {
        Self {
            name: "Steam page",
            glyph: Phosphor::ArrowSquareOut(Weight::Regular),
            page: SteamClientPage::GameDetails(app_id),
            does: "open this game's page in Steam",
        }
    }
}

impl<'model> PanelNode<'model> for SteamPageLink {
    type Message = SteamGamesMessage;
    type Interaction = SteamGamesInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed(self.name)
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(self.glyph.into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        match self.page {
            SteamClientPage::GameDetails(app_id) => vec![Section::new(
                "Guides",
                dictionary_table([LabeledValue::new(
                    "Fixes and settings",
                    ValueCell::Link {
                        label: "PCGamingWiki".to_owned(),
                        url: format!("{PCGAMINGWIKI_APPID_REDIRECT}?appid={}", app_id.number),
                    },
                )]),
            )],
            _ => Vec::new(),
        }
    }
}

impl<'model> Indicator<'model> for SteamPageLink {
    type Reading = ();

    fn reading(&self) -> Held<'model, ()> {
        Held::Current(&())
    }

    fn pressed(
        &self,
        _reading: &'model (),
        _config: &'model Config,
        gesture: MouseGesture,
    ) -> Press<'model, SteamGamesInteraction> {
        match gesture {
            MouseGesture::LeftClick => Press::Does {
                does: self.does,
                interaction: SteamGamesInteraction::OpenPage(self.page),
            },
            MouseGesture::MiddleClick | MouseGesture::RightClick | MouseGesture::Scroll => {
                Press::Inert
            }
        }
    }
}
