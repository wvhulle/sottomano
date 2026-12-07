use std::num::NonZeroUsize;

use corredo::{
    popovers::{MenuRow, MenuRowContent},
    theming::text_color,
};
use iced::{Element, Subscription, widget::Space};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{
            Section, SectionTitle, SectionWidget, dictionary_table, headed_table,
            hover_card_source_delivery::HoverCard,
        },
        keyed_record_table::{ColumnHeading, TableRecord},
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::NodeName,
    localized_text::{
        amount_text::spend_text,
        localized_quantities::{DisplayUnit, Quantity},
    },
    shell_theme::{menu_row_metrics::menu_metrics, themed_text::panel_text},
};
use sottomano_system_readings::{
    SnapshotFetch, SnapshotSource,
    ai_usage_spend::openrouter_model_rankings::{
        ModelRankingInputs, OpenRouterModelRankings, ScoredModel,
    },
    system_protocol_clients::dbus_desktop_buses::{OnBus, SystemBus},
};
use sottomano_toml_config::{Config, secrets::StoredSecret};

use crate::group_indicators::{
    node_tree::{
        BusLink, CardedNode, DrawPlacement, GroupState, IndicatorState, Liveness, NodeAction,
        NodeStateMessage, NodeValue, PanelItem, PanelNode, Presence,
    },
    subscribed_snapshot::SubscribedSnapshot,
};

const LISTED_MODELS: NonZeroUsize = NonZeroUsize::new(16).unwrap();
const INTELLIGENCE_INDEX_DECIMALS: u8 = 1;
const OPENROUTER_RANKINGS_URL: &str = "https://openrouter.ai/rankings";
const OPENROUTER_TOOL_MODELS_URL: &str = "https://openrouter.ai/models?supported_parameters=tools";

pub(crate) fn best_models_panel_visibility(rankings: &OpenRouterModelRankings) -> Presence {
    if rankings.best_first.is_empty() {
        Presence::Unlisted
    } else {
        Presence::Listed
    }
}

pub(crate) fn best_models_hover_card(rankings: &OpenRouterModelRankings) -> Vec<Section> {
    let ranking_table = Section::new(
        SectionTitle::captioned(
            format!(
                "Tool-Capable Models ≤ {} Blended",
                spend_text(&rankings.max_blended_per_million)
            ),
            "Intelligence Index from Artificial Analysis via OpenRouter; OpenRouter prices",
        ),
        headed_table(
            [
                ColumnHeading::titled("Intelligence"),
                ColumnHeading::titled("In/Mtok"),
                ColumnHeading::titled("Out/Mtok"),
                ColumnHeading::titled("Context"),
                ColumnHeading::titled("Page"),
            ],
            rankings.best_first.iter().map(scored_model_table_row),
        )
        .truncated_to(LISTED_MODELS),
    );
    let unscored_note = (rankings.unscored_count > 0).then(|| {
        Section::new(
            "Unscored Models",
            SectionWidget::paragraph(format!(
                "{} affordable models have no Intelligence Index on OpenRouter",
                rankings.unscored_count
            )),
        )
    });
    let source_links = Section::new(
        "Sources",
        dictionary_table([
            LabeledValue::new(
                "Benchmarks",
                ValueCell::Link {
                    label: "OpenRouter rankings".to_owned(),
                    url: OPENROUTER_RANKINGS_URL.to_owned(),
                },
            ),
            LabeledValue::new(
                "Prices",
                ValueCell::Link {
                    label: "OpenRouter models".to_owned(),
                    url: OPENROUTER_TOOL_MODELS_URL.to_owned(),
                },
            ),
        ]),
    );
    [ranking_table]
        .into_iter()
        .chain(unscored_note)
        .chain([source_links])
        .collect()
}

fn scored_model_table_row(scored: &ScoredModel) -> TableRecord<5> {
    TableRecord::with_cells(
        ValueCell::Text(scored.model.clone()),
        [
            Quantity::measured(
                scored.intelligence_index,
                DisplayUnit::Unitless,
                INTELLIGENCE_INDEX_DECIMALS,
            )
            .into(),
            Quantity::spend(scored.input_per_million).into(),
            Quantity::spend(scored.output_per_million).into(),
            Quantity::compact_count(scored.context_tokens).into(),
            ValueCell::Link {
                label: "↗".to_owned(),
                url: scored.openrouter_page(),
            },
        ],
    )
}

pub struct BestModels {
    pub rankings: SubscribedSnapshot<OpenRouterModelRankings>,
    pub management_key: StoredSecret,
    pub state: IndicatorState,
    pub system_bus: BusLink<SystemBus>,
}

#[derive(Debug, Clone)]
pub enum BestModelsMessage {
    Rankings(SnapshotFetch<OpenRouterModelRankings>),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for BestModelsMessage {
    fn from(message: NodeStateMessage) -> Self {
        BestModelsMessage::State(message)
    }
}

impl BestModels {
    pub fn presence(&self) -> Presence {
        match NodeValue::from(&self.rankings) {
            NodeValue::Fresh(rankings) | NodeValue::Stale(rankings) => {
                best_models_panel_visibility(rankings)
            }
            NodeValue::Missing(cause) => cause.presence(),
            NodeValue::Valueless => Presence::Listed,
        }
    }

    fn value_view<'node>(&'node self, config: &'node Config) -> Element<'node, BestModelsMessage> {
        NodeValue::from(&self.rankings).view(config, |rankings| match rankings.best_first.first() {
            Some(scored) => panel_text(&config.theme.font, scored.model.clone()).into(),
            None => Space::new().into(),
        })
    }
}

impl PanelNode for BestModels {
    type Message = BestModelsMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, BestModelsMessage> {
        fn icon_view<'node>(config: &Config) -> Element<'node, BestModelsMessage> {
            IconGlyph::from(Phosphor::Ranking(Weight::Regular))
                .view(config.theme.font.icon_size_px, text_color)
        }

        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config))
                    .value(self.value_view(config))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(icon_view(config))
                .value(self.value_view(config))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => self.value_view(config),
        }
    }

    fn update(
        &mut self,
        message: BestModelsMessage,
        _config: &Config,
        clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<BestModelsMessage> {
        match message {
            BestModelsMessage::Rankings(delivery) => {
                self.rankings.receive(delivery, clock);
                NodeAction::None
            }
            BestModelsMessage::State(message) => {
                self.system_bus.adopt(&message);
                self.state.update(message, parent_state)
            }
        }
    }

    fn subscription(
        &self,
        config: &Config,
        parent_state: Self::ParentState<'_>,
    ) -> Subscription<BestModelsMessage> {
        let StoredSecret::Present(management_key) = &self.management_key else {
            return Subscription::none();
        };
        match self.state.liveness(parent_state) {
            Liveness::Closed => Subscription::none(),
            Liveness::Open | Liveness::Shown => self
                .system_bus
                .keyed_snapshot_subscription::<OpenRouterModelRankings, ModelRankingInputs>(
                    ModelRankingInputs {
                        management_key: management_key.clone(),
                        max_blended_per_million: config
                            .panel_menus
                            .services
                            .openrouter_credit
                            .max_blended_usd_per_million,
                    },
                    |bus, inputs| OnBus { bus, inputs },
                )
                .map(|(_inputs, delivery)| BestModelsMessage::Rankings(delivery)),
        }
    }
}

impl CardedNode for BestModels {
    fn name(&self) -> NodeName {
        NodeName::fixed(OpenRouterModelRankings::NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let sections = { self.rankings.sections_described_by(best_models_hover_card) };
        self.gestures(config, from_parent).hover_card(sections)
    }
}
