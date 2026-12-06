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

pub struct GameProcesses<'model> {
    pub running_game: &'model RunningSteamGame,
}

impl<'model> PanelNode<'model> for GameProcesses<'model> {
    type Message = SteamGamesMessage;
    type Interaction = SteamGamesInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed("Processes")
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::TreeStructure(Weight::Regular).into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        vec![Section::new(
            "Tracked by Steam",
            dictionary_table(self.running_game.tracked_processes.iter().map(|process| {
                LabeledValue::new(process.process_id.to_string(), process.command_name.clone())
            })),
        )]
    }
}

impl<'model> Indicator<'model> for GameProcesses<'model> {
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
            label: ReadoutLabel::Labeled(format!(
                "{} processes",
                self.running_game.tracked_processes.len()
            )),
            ..IndicatorReadout::default()
        }
    }
}
