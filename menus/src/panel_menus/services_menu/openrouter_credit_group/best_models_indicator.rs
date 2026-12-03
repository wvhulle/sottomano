use std::num::NonZeroUsize;

use sottomano_surfaces::{
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Section, SectionTitle, SectionWidget, dictionary_table, headed_table},
        keyed_record_table::{ColumnHeading, TableRecord},
        value_cells::{LabeledValue, ValueCell},
    },
    localized_text::{
        amount_text::spend_text,
        localized_quantities::{DisplayUnit, Quantity},
    },
    shell_theme::indicator_state::{Activity, IndicatorState},
};
use sottomano_system_readings::{
    SnapshotSource,
    ai_usage_spend::openrouter_model_rankings::{OpenRouterModelRankings, ScoredModel},
};
use sottomano_toml_config::severity::Severity;

use super::{OpenRouterCreditGroup, OpenRouterCreditSource, credit_refresh_interaction};
use crate::group_indicators::{
    group_indicator::{GroupIndicator, PanelVisibility},
    indicator_drawing::{IndicatorReadout, ReadoutBadge, ReadoutGauge, ReadoutLabel},
    indicator_group_content::IndicatorListing,
};

const LISTED_MODELS: NonZeroUsize = NonZeroUsize::new(16).unwrap();
const INTELLIGENCE_INDEX_DECIMALS: u8 = 1;
const OPENROUTER_RANKINGS_URL: &str = "https://openrouter.ai/rankings";
const OPENROUTER_TOOL_MODELS_URL: &str = "https://openrouter.ai/models?supported_parameters=tools";

pub(crate) const OPEN_ROUTER_MODEL_RANKINGS_FALLBACK_GLYPH: IconGlyph =
    IconGlyph::Phosphor(Phosphor::Ranking(Weight::Regular));

pub(crate) fn best_models_panel_visibility(rankings: &OpenRouterModelRankings) -> PanelVisibility {
    if rankings.best_first.is_empty() {
        PanelVisibility::Hidden
    } else {
        PanelVisibility::Shown
    }
}

pub(crate) fn best_models_indicator(rankings: &OpenRouterModelRankings) -> GroupIndicator<'_> {
    let label = match rankings.best_first.first() {
        Some(scored) => ReadoutLabel::Labeled(scored.model.clone()),
        None => ReadoutLabel::Unlabeled,
    };
    GroupIndicator::glyph_only(
        OpenRouterModelRankings::NAME,
        Phosphor::Ranking(Weight::Regular).into(),
        IndicatorState {
            activity: Activity::On,
            severity: Severity::Normal,
        },
    )
    .with_readout(IndicatorReadout {
        label,
        gauge: ReadoutGauge::Ungauged,
        badge: ReadoutBadge::Unbadged,
    })
    .with_panel_visibility(best_models_panel_visibility(rankings))
    .with_hover_card(Box::new(move |_| best_models_hover_card(rankings)))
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
        .collect::<Vec<_>>()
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

impl OpenRouterCreditGroup {
    pub(super) fn best_models_listing(&self) -> IndicatorListing<'_> {
        self.model_rankings
            .indicator_listing(
                |held_snapshot| best_models_indicator(held_snapshot).when_shown(),
                OPEN_ROUTER_MODEL_RANKINGS_FALLBACK_GLYPH,
            )
            .map_indicators(|row| self.model_rankings_indicator(row))
    }

    fn model_rankings_indicator<'view>(
        &'view self,
        rankings_indicator: GroupIndicator<'view>,
    ) -> GroupIndicator<'view> {
        rankings_indicator
            .with_hover_card(Box::new(move |_| {
                self.model_rankings
                    .sections_described_by(best_models_hover_card)
            }))
            .refreshed_by(credit_refresh_interaction(
                OpenRouterCreditSource::ModelRankings,
            ))
    }
}
