use corredo::{
    popovers::{MenuRow, MenuRowContent},
    theming::text_color,
};
use iced::{Element, widget::Space};
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage, PanelItem,
    PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{
            Section, SectionBadge, SectionBody, dictionary_table,
            hover_card_source_delivery::HoverCard,
        },
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    shell_theme::{menu_row_metrics::menu_metrics, themed_text::panel_text},
};
use sottomano_system_readings::steam_client_files::running_steam_games::RunningSteamGame;
use sottomano_toml_config::Config;

use super::{GameActivity, GameRowFromParent};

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
    type FromParent<'parent> = GameRowFromParent<'parent>;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, NodeStateMessage> {
        fn icon_view<'node>(config: &Config) -> Element<'node, NodeStateMessage> {
            IconGlyph::from(Phosphor::Play(Weight::Regular))
                .view(config.theme.font.icon_size_px, text_color)
        }

        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config))
                    .value(Self::value_view(config, from_parent.activity))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(icon_view(config))
                .value(Self::value_view(config, from_parent.activity))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => Self::value_view(config, from_parent.activity),
        }
    }

    fn update(
        &mut self,
        message: NodeStateMessage,
        _config: &Config,
        _clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<NodeStateMessage> {
        self.state.update(message, parent_state)
    }
}

impl CardedNode for RunningGameRow {
    fn name(&self) -> NodeName {
        NodeName::fixed(RUNNING_GAME_NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let activity = from_parent.activity;
        let sections = 'sections: {
            let GameActivity::Running { running_game, .. } = activity else {
                break 'sections Vec::new();
            };
            vec![Section {
                title: "Game",
                badge: SectionBadge::ShellBuilt,
                body: SectionBody::from(dictionary_table([
                    LabeledValue::new("Name", running_game.installed_app.name.clone()),
                    LabeledValue::new("App id", running_game.app_id.number.to_string()),
                    LabeledValue::new("Launched", launched_at(running_game)),
                ])),
            }]
        };
        self.gestures(config, from_parent).hover_card(sections)
    }
}
