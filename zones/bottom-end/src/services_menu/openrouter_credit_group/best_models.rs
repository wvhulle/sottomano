use std::{num::NonZeroUsize, sync::Arc};

use corredo::{
    popovers::{MenuRow, MenuRowContent},
    theming::text_color,
};
use iced::{Element, Subscription, widget::Space};
use sottomano_panel_nodes::group_indicators::node_tree::{
    BusLink, CardedNode, DrawPlacement, GroupState, IndicatorState, Liveness, NodeAction,
    NodeStateMessage, NodeValue, PanelItem, PanelNode, Presence,
};
use sottomano_surfaces::{
    background_runtime::{background_work::polled_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{
            Caption, Section, SectionBody, SectionContent, dictionary_table, headed_table,
            shown_hover_card::HoverCard,
        },
        keyed_record_table::{ColumnHeading, TableRecord},
        latest_source_value::LatestSourceValue,
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::{DisplayUnit, Quantity},
    shell_theme::{menu_row_metrics::menu_metrics, themed_text::panel_text},
};
use sottomano_system_readings::{
    Source,
    ai_usage_spend::{
        openrouter_model_rankings::{
            ModelRankingInputs, OpenRouterModelRankings, PriceCaps, ScoredModel,
        },
        spend_money::usd,
        token_quantities::token_price::TokenPrice,
    },
    system_protocol_clients::dbus_desktop_buses::{OnBus, SystemBus},
};
use sottomano_toml_config::{
    Config, panel_menus::services_menu::spend_budget::OpenRouterBudgetConfig, secrets::StoredSecret,
};

const LISTED_MODELS: NonZeroUsize = NonZeroUsize::new(16).unwrap();
const INTELLIGENCE_INDEX_DECIMALS: u8 = 1;
const OPENROUTER_RANKINGS_URL: &str = "https://openrouter.ai/rankings";
const OPENROUTER_TOOL_MODELS_URL: &str = "https://openrouter.ai/models?supported_parameters=tools";

pub fn best_models_panel_visibility(rankings: &OpenRouterModelRankings) -> Presence {
    if rankings.best_first.is_empty() {
        Presence::Unlisted
    } else {
        Presence::Listed
    }
}

pub fn best_models_section(rankings: &OpenRouterModelRankings) -> SectionBody {
    let unscored_note = match rankings.unscored_count {
        0 => String::new(),
        unscored => format!(" {unscored} affordable models have no Intelligence Index."),
    };
    SectionBody {
        caption: Caption::Captioned(format!(
            "Tool-capable models within the price cap, by Intelligence Index from Artificial \
             Analysis via OpenRouter.{unscored_note}"
        )),
        content: SectionContent::Table(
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
        ),
    }
}

fn configured_price_caps(budget: &OpenRouterBudgetConfig) -> PriceCaps {
    PriceCaps {
        input_cap: TokenPrice::quoted_per_million_tokens(usd(
            budget.max_input_usd_per_million_tokens
        )),
        output_cap: TokenPrice::quoted_per_million_tokens(usd(
            budget.max_output_usd_per_million_tokens
        )),
    }
}

fn price_cap_section(price_caps: PriceCaps) -> SectionBody {
    SectionBody {
        caption: Caption::Captioned(
            "Highest price per million tokens a listed model may charge. Set \
             max_input_usd_per_million_tokens and max_output_usd_per_million_tokens under \
             [panel_menus.services.openrouter_credit]."
                .into(),
        ),
        content: SectionContent::Table(dictionary_table([
            LabeledValue::new(
                "Input",
                Quantity::spend(price_caps.input_cap.per_million_tokens()),
            ),
            LabeledValue::new(
                "Output",
                Quantity::spend(price_caps.output_cap.per_million_tokens()),
            ),
        ])),
    }
}

fn ranking_sources_section() -> SectionBody {
    SectionBody::from(dictionary_table([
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
    ]))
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
            Quantity::spend(scored.input_price.per_million_tokens()).into(),
            Quantity::spend(scored.output_price.per_million_tokens()).into(),
            Quantity::tokens(scored.context_window).into(),
            ValueCell::Link {
                label: "↗".to_owned(),
                url: scored.openrouter_page(),
            },
        ],
    )
}

pub struct BestModels {
    pub rankings: LatestSourceValue<OpenRouterModelRankings>,
    pub management_key: StoredSecret,
    pub state: IndicatorState,
    pub system_bus: BusLink<SystemBus>,
}

#[derive(Debug, Clone)]
pub enum BestModelsMessage {
    Rankings(
        Result<Arc<OpenRouterModelRankings>, <OpenRouterModelRankings as Source>::SourceError>,
    ),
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
                self.rankings.receive_polled(delivery, clock);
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
                .subscription(|bus| {
                    let subscription_key = ModelRankingInputs {
                        management_key: management_key.clone(),
                        price_caps: configured_price_caps(
                            &config.panel_menus.services.openrouter_credit,
                        ),
                    };
                    let inputs = subscription_key.clone();
                    polled_subscription::<OpenRouterModelRankings>(OnBus { bus, inputs })
                        .with(subscription_key)
                })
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
        clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        self.gestures(config, from_parent).hover_card([
            self.rankings.section(best_models_section),
            Section::shell(
                "Price Cap",
                config,
                config,
                clock,
                |shell_config, _config, _clock| {
                    price_cap_section(configured_price_caps(
                        &shell_config.panel_menus.services.openrouter_credit,
                    ))
                },
            ),
            Section::shell(
                "Sources",
                config,
                config,
                clock,
                |_config, _shell_config, _clock| ranking_sources_section(),
            ),
        ])
    }
}
