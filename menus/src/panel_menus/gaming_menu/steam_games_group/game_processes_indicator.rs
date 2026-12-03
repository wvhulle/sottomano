use sottomano_surfaces::{
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    shell_theme::indicator_state::{Activity, IndicatorState},
};
use sottomano_system_readings::steam_client_files::running_steam_games::RunningSteamGame;
use sottomano_toml_config::severity::Severity;

use crate::group_indicators::{group_indicator::GroupIndicator, indicator_drawing::ReadoutLabel};

pub(super) fn game_processes_indicator(running_game: &RunningSteamGame) -> GroupIndicator<'_> {
    let process_count = running_game.tracked_processes.len();
    GroupIndicator::glyph_only(
        "Processes",
        Phosphor::TreeStructure(Weight::Regular).into(),
        IndicatorState {
            activity: Activity::On,
            severity: Severity::Normal,
        },
    )
    .with_label(ReadoutLabel::Labeled(format!("{process_count} processes")))
    .with_hover_card(Box::new(move |_| {
        vec![Section::new(
            "Tracked by Steam",
            dictionary_table(running_game.tracked_processes.iter().map(|process| {
                LabeledValue::new(process.process_id.to_string(), process.command_name.clone())
            })),
        )]
    }))
}
