use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{popovers::ControlledValue, theming::text_color};
use iced::Element;
use sottomano_panel_nodes::group_indicators::node_tree::{
    ChildState, IndicatorNode, SectionNode, panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{SectionBody, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_keys::steam_game_indicators::SteamGameIndicatorKey,
    shell_theme::themed_text::panel_text,
};
use sottomano_system_readings::steam_client_files::running_steam_games::RunningSteamGame;
use sottomano_toml_config::Config;

use super::{RunningGameActivity, SteamGame, SteamGameIndicatorMessage};
fn launched_at(running_game: &RunningSteamGame) -> String {
    running_game.launched_at.format("%H:%M").to_string()
}

pub struct RunningGame {
    pub state: ChildState,
    pub sections: BTreeMap<RunningGameSection, SectionNode<RunningGame>>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RunningGameSection {
    Game,
}

impl Default for RunningGame {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::from([(
                RunningGameSection::Game,
                SectionNode::<RunningGame>::listed("Game", |_node, activity, _config, _clock| {
                    activity.running_games.titled_section("Game", |_| {
                        let running_game = activity.running_game;
                        SectionBody::from(dictionary_table([
                            LabeledValue::new("Name", running_game.installed_app.name.clone()),
                            LabeledValue::new("App id", running_game.app_id.number.to_string()),
                            LabeledValue::new("Launched", launched_at(running_game)),
                        ]))
                    })
                }),
            )]),
        }
    }
}

impl Display for RunningGame {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        SteamGameIndicatorKey::RunningGame.fmt(formatter)
    }
}

impl Index<RunningGameSection> for RunningGame {
    type Output = SectionNode<RunningGame>;

    fn index(&self, section: RunningGameSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for RunningGame {
    type ChildKey = RunningGameSection;
    type Child = SectionNode<RunningGame>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = RunningGameActivity<'parent>;
    type Message = Infallible;

    fn child_keys(&self) -> impl Iterator<Item = RunningGameSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<SteamGame> for RunningGame {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn icon<'node>(
        &'node self,
        _input: RunningGameActivity<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, SteamGameIndicatorMessage> {
        IconGlyph::from(Phosphor::Play(Weight::Regular))
            .view(config.theme.font.icon_size_px, text_color)
    }
    fn value<'node>(
        &'node self,
        input: RunningGameActivity<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, SteamGameIndicatorMessage> {
        ControlledValue::Uncontrolled(
            panel_text(
                &config.theme.font,
                format!("since {}", launched_at(input.running_game)),
            )
            .into(),
        )
    }
}
