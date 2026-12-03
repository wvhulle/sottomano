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

pub(super) fn running_game_indicator(running_game: &RunningSteamGame) -> GroupIndicator<'_> {
    let launched_at = running_game.launched_at.format("%H:%M").to_string();
    GroupIndicator::glyph_only(
        "Running game",
        Phosphor::Play(Weight::Regular).into(),
        IndicatorState {
            activity: Activity::On,
            severity: Severity::Normal,
        },
    )
    .with_label(ReadoutLabel::Labeled(format!("since {launched_at}")))
    .with_hover_card(Box::new(move |_| {
        vec![Section::new(
            "Game",
            dictionary_table([
                LabeledValue::new("Name", running_game.installed_app.name.clone()),
                LabeledValue::new("App id", running_game.app_id.number.to_string()),
                LabeledValue::new("Launched", launched_at.clone()),
            ]),
        )]
    }))
}
