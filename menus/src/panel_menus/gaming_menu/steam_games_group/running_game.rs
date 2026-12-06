use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
};
use sottomano_system_readings::steam_client_files::running_steam_games::RunningSteamGame;
use sottomano_toml_config::Config;

use super::{SteamGamesInteraction, SteamGamesMessage};
use crate::group_indicators::{
    indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutLabel},
    panel_node::{Held, Indicator, PanelNode},
};

pub struct RunningGame<'model> {
    pub running_game: &'model RunningSteamGame,
}

impl RunningGame<'_> {
    fn launched_at(&self) -> String {
        self.running_game.launched_at.format("%H:%M").to_string()
    }
}

impl<'model> PanelNode<'model> for RunningGame<'model> {
    type Message = SteamGamesMessage;
    type Interaction = SteamGamesInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed("Running game")
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::Play(Weight::Regular).into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        let running_game = self.running_game;
        vec![Section::new(
            "Game",
            dictionary_table([
                LabeledValue::new("Name", running_game.installed_app.name.clone()),
                LabeledValue::new("App id", running_game.app_id.number.to_string()),
                LabeledValue::new("Launched", self.launched_at()),
            ]),
        )]
    }
}

impl<'model> Indicator<'model> for RunningGame<'model> {
    type Reading = ();

    fn reading(&self) -> Held<'model, ()> {
        Held::Current(&())
    }

    fn readout(
        &self,
        _reading: &'model (),
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        IndicatorReadout {
            label: ReadoutLabel::Labeled(format!("since {}", self.launched_at())),
            ..IndicatorReadout::default()
        }
    }
}
