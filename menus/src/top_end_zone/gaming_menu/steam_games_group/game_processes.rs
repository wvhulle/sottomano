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
use sottomano_toml_config::Config;

use super::{GameActivity, GameRowInput};
use crate::group_indicators::node_tree::{
    IndicatorState, NodeAction, NodePlace, NodeStateMessage, PanelItem, PanelNode,
};

pub(super) const GAME_PROCESSES_NAME: &str = "Processes";

pub struct GameProcessesRow {
    pub state: IndicatorState,
}

impl GameProcessesRow {
    pub fn name(&self) -> NodeName {
        NodeName::fixed(GAME_PROCESSES_NAME)
    }

    pub fn sections(&self, activity: GameActivity<'_>) -> Vec<Section> {
        let GameActivity::Running { running_game, .. } = activity else {
            return Vec::new();
        };
        vec![Section::new(
            "Tracked by Steam",
            dictionary_table(running_game.tracked_processes.iter().map(|process| {
                LabeledValue::new(process.process_id.to_string(), process.command_name.clone())
            })),
        )]
    }

    pub fn icon_view<'node>(&self, config: &Config) -> Element<'node, NodeStateMessage> {
        IconGlyph::from(Phosphor::TreeStructure(Weight::Regular))
            .view(config.theme.font.icon_size_px, text_color)
    }

    pub fn value_view<'node>(
        &self,
        config: &Config,
        activity: GameActivity<'_>,
    ) -> Element<'node, NodeStateMessage> {
        match activity {
            GameActivity::Running { running_game, .. } => panel_text(
                &config.theme.font,
                format!("{} processes", running_game.tracked_processes.len()),
            )
            .into(),
            GameActivity::Installed(_) => Space::new().into(),
        }
    }
}

impl PanelNode for GameProcessesRow {
    type Message = NodeStateMessage;
    type Input<'input> = GameRowInput<'input>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: GameRowInput<'node>,
    ) -> Element<'node, NodeStateMessage> {
        match input.place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| self.icon_view(config))
                    .value(self.value_view(config, input.activity))
                    .toggles(self.state.toggles(config)),
            )
            .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => PanelItem::new(self.icon_view(config))
                .value(self.value_view(config, input.activity))
                .view(&self.state, config),
            NodePlace::Handle(_) => self.value_view(config, input.activity),
        }
    }

    fn update(
        &mut self,
        message: NodeStateMessage,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<NodeStateMessage> {
        self.state.update(message).into()
    }
}
