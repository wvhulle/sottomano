use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    num::NonZeroUsize,
    ops::Index,
};

use corredo::{popovers::ControlledValue, theming::text_color};
use iced::{Element, Subscription, widget::Space};
use sottomano_panel_nodes::group_indicators::node_tree::{
    ChildEvent, ChildState, IndicatorNode, Liveness, NodeAction, NodeValue, Presence, SectionNode,
    panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{
            Caption, Section, SectionBody, SectionContent, dictionary_table, headed_table,
        },
        keyed_record_table::{ColumnHeading, TableRecord},
        latest_source_value::LatestSourceValue,
        value_cells::{LabeledValue, ValueCell},
    },
    localized_text::localized_quantities::{DisplayUnit, Quantity},
    shell_theme::themed_text::panel_text,
};
use sottomano_system_readings::{
    Source,
    ai_usage_spend::{
        openrouter_model_rankings::{
            OpenRouterModelRankings, OpenRouterModelRankingsSource, PriceCaps, ScoredModel,
        },
        spend_money::usd,
        token_quantities::token_price::TokenPrice,
    },
};
use sottomano_toml_config::{
    Config, panel_menus::services_menu::spend_budget::OpenRouterBudgetConfig, secrets::StoredSecret,
};

use super::{OpenRouterCreditGroup, OpenRouterCreditInput, OpenRouterIndicatorMessage};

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

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BestModelsSection {
    Ranking,
    PriceCap,
    Sources,
}

pub struct BestModels {
    pub state: ChildState,
    pub rankings: LatestSourceValue<OpenRouterModelRankingsSource>,
    pub sections: BTreeMap<BestModelsSection, SectionNode<BestModels>>,
}

impl From<&StoredSecret> for BestModels {
    fn from(stored_secret: &StoredSecret) -> Self {
        Self {
            state: ChildState::default(),
            rankings: LatestSourceValue::keyed_by_secret(stored_secret),
            sections: BTreeMap::from([
                (
                    BestModelsSection::Ranking,
                    SectionNode::<BestModels>::listed(
                        OpenRouterModelRankingsSource::NAME,
                        |node, _input, _config, _clock| node.rankings.section(best_models_section),
                    ),
                ),
                (
                    BestModelsSection::PriceCap,
                    SectionNode::<BestModels>::listed(
                        "Price Cap",
                        |_node, _input, config, clock| {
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
                            )
                        },
                    ),
                ),
                (
                    BestModelsSection::Sources,
                    SectionNode::<BestModels>::listed("Sources", |_node, _input, config, clock| {
                        Section::shell(
                            "Sources",
                            config,
                            config,
                            clock,
                            |_config, _shell_config, _clock| ranking_sources_section(),
                        )
                    }),
                ),
            ]),
        }
    }
}

impl Display for BestModels {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(OpenRouterModelRankingsSource::NAME)
    }
}

impl Index<BestModelsSection> for BestModels {
    type Output = SectionNode<BestModels>;

    fn index(&self, section: BestModelsSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for BestModels {
    type ChildKey = BestModelsSection;
    type Child = SectionNode<BestModels>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = OpenRouterCreditInput<'parent>;
    type Message = OpenRouterIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = BestModelsSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<OpenRouterCreditGroup> for BestModels {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, _input: OpenRouterCreditInput<'_>, _clock: Clock) -> Presence {
        NodeValue::from(&self.rankings).presence(best_models_panel_visibility)
    }

    fn icon<'node>(
        &'node self,
        _input: OpenRouterCreditInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, OpenRouterIndicatorMessage> {
        IconGlyph::from(Phosphor::Ranking(Weight::Regular))
            .view(config.theme.font.icon_size_px, text_color)
    }

    fn value<'node>(
        &'node self,
        _input: OpenRouterCreditInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, OpenRouterIndicatorMessage> {
        ControlledValue::Uncontrolled(NodeValue::from(&self.rankings).view(config, |rankings| {
            match rankings.best_first.first() {
                Some(scored) => panel_text(&config.theme.font, scored.model.clone()).into(),
                None => Space::new().into(),
            }
        }))
    }

    fn update(
        &mut self,
        message: OpenRouterIndicatorMessage,
        _input: OpenRouterCreditInput<'_>,
        _config: &Config,
        clock: Clock,
    ) -> NodeAction<ChildEvent<OpenRouterIndicatorMessage>> {
        let OpenRouterIndicatorMessage::BestModels(delivery) = message else {
            return NodeAction::None;
        };
        self.rankings.receive(delivery, clock);
        NodeAction::None
    }

    fn subscription(
        &self,
        input: OpenRouterCreditInput<'_>,
        liveness: Liveness,
        config: &Config,
    ) -> Subscription<OpenRouterIndicatorMessage> {
        let StoredSecret::Present(management_key) = input.management_key else {
            return Subscription::none();
        };
        match liveness {
            Liveness::Closed => Subscription::none(),
            Liveness::Open | Liveness::Shown => input
                .system_bus
                .subscription(|system_bus| {
                    source_subscription(OpenRouterModelRankingsSource {
                        system_bus,
                        management_key: management_key.clone(),
                        price_caps: configured_price_caps(
                            &config.panel_menus.services.openrouter_credit,
                        ),
                    })
                })
                .map(OpenRouterIndicatorMessage::BestModels),
        }
    }
}
