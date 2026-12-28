use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{popovers::ControlledValue, theming::text_color};
use iced::Element;
use sottomano_panel_nodes::group_indicators::node_tree::{
    ChildState, IndicatorNode, Presence, SectionNode, panel_node::PanelNode,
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
use sottomano_toml_config::Config;

use super::{RunningGameActivity, SteamGame, SteamGameIndicatorMessage};
pub struct GameProcesses {
    pub state: ChildState,
    pub sections: BTreeMap<GameProcessesSection, SectionNode<GameProcesses>>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GameProcessesSection {
    Tracked,
}

impl Default for GameProcesses {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::from([(
                GameProcessesSection::Tracked,
                SectionNode {
                    title: "Tracked by Steam",
                    presence: |_node: &GameProcesses, activity| {
                        if activity.running_game.tracked_processes.is_empty() {
                            Presence::Unlisted
                        } else {
                            Presence::Listed
                        }
                    },
                    draw: |_node, activity, _config, _clock| {
                        activity
                            .running_games
                            .titled_section("Tracked by Steam", |_| {
                                SectionBody::from(dictionary_table(
                                    activity
                                        .running_game
                                        .tracked_processes
                                        .iter()
                                        .map(|process| {
                                            LabeledValue::new(
                                                process.process_id.to_string(),
                                                process.command_name.clone(),
                                            )
                                        }),
                                ))
                            })
                    },
                },
            )]),
        }
    }
}

impl Display for GameProcesses {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        SteamGameIndicatorKey::Processes.fmt(formatter)
    }
}

impl Index<GameProcessesSection> for GameProcesses {
    type Output = SectionNode<GameProcesses>;

    fn index(&self, section: GameProcessesSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for GameProcesses {
    type ChildKey = GameProcessesSection;
    type Child = SectionNode<GameProcesses>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = RunningGameActivity<'parent>;
    type Message = Infallible;

    fn child_keys(&self) -> impl Iterator<Item = GameProcessesSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<SteamGame> for GameProcesses {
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
        IconGlyph::from(Phosphor::TreeStructure(Weight::Regular))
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
                format!("{} processes", input.running_game.tracked_processes.len()),
            )
            .into(),
        )
    }
}
