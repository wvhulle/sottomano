use corredo::{
    popovers::{MenuRow, MenuRowContent},
    theming::text_color,
};
use iced::{Element, widget::Space};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    shell_theme::{menu_row_metrics::menu_metrics, themed_text::panel_text},
};
use sottomano_system_readings::steam_client_files::running_steam_games::RunningSteamGame;
use sottomano_toml_config::Config;

use super::{GameActivity, GameRowInput};
use crate::group_indicators::node_tree::{
    HoverCarded, IndicatorState, NodeAction, NodeCard, NodePlace, NodeStateMessage, PanelItem,
    PanelNode,
};

pub(super) const RUNNING_GAME_NAME: &str = "Running game";

fn launched_at(running_game: &RunningSteamGame) -> String {
    running_game.launched_at.format("%H:%M").to_string()
}

pub struct RunningGameRow {
    pub state: IndicatorState,
}

impl RunningGameRow {
    pub fn value_view<'node>(
        config: &Config,
        activity: GameActivity<'_>,
    ) -> Element<'node, NodeStateMessage> {
        match activity {
            GameActivity::Running { running_game, .. } => panel_text(
                &config.theme.font,
                format!("since {}", launched_at(running_game)),
            )
            .into(),
            GameActivity::Installed(_) => Space::new().into(),
        }
    }
}

impl PanelNode for RunningGameRow {
    type Message = NodeStateMessage;
    type Input<'input> = GameRowInput<'input>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: GameRowInput<'node>,
    ) -> Element<'node, NodeStateMessage> {
        fn icon_view<'node>(config: &Config) -> Element<'node, NodeStateMessage> {
            IconGlyph::from(Phosphor::Play(Weight::Regular))
                .view(config.theme.font.icon_size_px, text_color)
        }

        match input.place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config))
                    .value(Self::value_view(config, input.activity))
                    .toggles(self.state.toggles(config)),
            )
            .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => PanelItem::new(icon_view(config))
                .value(Self::value_view(config, input.activity))
                .view(&self.state, config),
            NodePlace::Handle(_) => Self::value_view(config, input.activity),
        }
    }

    fn update(
        &mut self,
        message: NodeStateMessage,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<NodeStateMessage> {
        self.state.update(message)
    }
}

impl HoverCarded for RunningGameRow {
    type CardInput<'input> = GameRowInput<'input>;

    fn name(&self) -> NodeName {
        NodeName::fixed(RUNNING_GAME_NAME)
    }

    fn card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: Self::CardInput<'node>,
    ) -> NodeCard {
        let activity = input.activity;
        let sections = 'sections: {
            let GameActivity::Running { running_game, .. } = activity else {
                break 'sections Vec::new();
            };
            vec![Section::new(
                "Game",
                dictionary_table([
                    LabeledValue::new("Name", running_game.installed_app.name.clone()),
                    LabeledValue::new("App id", running_game.app_id.number.to_string()),
                    LabeledValue::new("Launched", launched_at(running_game)),
                ]),
            )]
        };
        NodeCard::described(sections, &self.gestures(config, input))
    }
}
