use std::num::NonZeroUsize;

use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, SectionTitle, SectionWidget, dictionary_table, headed_table},
        keyed_record_table::{ColumnHeading, TableRecord},
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::NodeName,
    localized_text::{
        amount_text::spend_text,
        localized_quantities::{DisplayUnit, Quantity},
    },
};
use sottomano_system_readings::{
    SnapshotSource,
    ai_usage_spend::openrouter_model_rankings::{OpenRouterModelRankings, ScoredModel},
};
use sottomano_toml_config::Config;

use super::{OpenRouterCreditGroup, OpenRouterCreditSource, credit_refresh_interaction};
use crate::{
    group_indicators::{
        indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutLabel},
        panel_node::{Held, Indicator, PanelNode, Presence, Refresh},
    },
    panel_menus::services_menu::openrouter_credit_group::{
        OpenRouterCreditInteraction, OpenRouterCreditMessage,
    },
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

pub struct BestModels<'model> {
    pub group: &'model OpenRouterCreditGroup,
}

impl<'model> PanelNode<'model> for BestModels<'model> {
    type Message = OpenRouterCreditMessage;
    type Interaction = OpenRouterCreditInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed(OpenRouterModelRankings::NAME)
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::Ranking(Weight::Regular).into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        self.group
            .model_rankings
            .sections_described_by(best_models_hover_card)
    }
}

impl<'model> Indicator<'model> for BestModels<'model> {
    type Reading = OpenRouterModelRankings;

    fn reading(&self) -> Held<'model, OpenRouterModelRankings> {
        Held::from(&self.group.model_rankings)
    }

    fn listed(&self, rankings: &'model OpenRouterModelRankings) -> Presence {
        best_models_panel_visibility(rankings)
    }

    fn readout(
        &self,
        rankings: &'model OpenRouterModelRankings,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        IndicatorReadout {
            label: match rankings.best_first.first() {
                Some(scored) => ReadoutLabel::Labeled(scored.model.clone()),
                None => ReadoutLabel::Unlabeled,
            },
            ..IndicatorReadout::default()
        }
    }

    fn refresh(
        &self,
        _config: &Config,
    ) -> Refresh<OpenRouterCreditMessage, OpenRouterCreditInteraction> {
        Refresh::Interaction(credit_refresh_interaction(
            OpenRouterCreditSource::ModelRankings,
        ))
    }
}
