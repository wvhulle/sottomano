use rust_decimal::{Decimal, prelude::ToPrimitive};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, SectionTitle, dictionary_table, headed_table},
        keyed_record_table::{ColumnHeading, TableRecord},
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::NodeName,
    localized_text::{
        amount_text::{percent_text, spend_text},
        localized_quantities::Quantity,
    },
};
use sottomano_system_readings::{
    SnapshotSource,
    ai_usage_spend::{
        model_spend_ranking::{ModelRanking, ModelSpend},
        spend_money::{Money, usd},
    },
};
use sottomano_toml_config::Config;
use uom::si::{f64::Ratio, ratio::ratio};

use crate::{
    group_indicators::{
        indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutLabel},
        indicator_group_interaction::IndicatorGroupInteraction,
        panel_node::{Held, Indicator, PanelNode, Refresh},
        subscribed_snapshot::SubscribedSnapshot,
    },
    panel_menus::menu_routing::PanelMenusMessage,
};

const LISTED_MODELS: usize = 6;

#[derive(Debug, Clone, Copy)]
pub struct RankedSpan<'ranking> {
    pub heading: &'static str,
    pub models: &'ranking ModelRanking,
}

#[derive(Debug, Clone, Copy)]
pub struct ModelSpendRanking<'ranking, const SPANS: usize> {
    source: &'static str,
    narrowest_to_widest: [RankedSpan<'ranking>; SPANS],
}

impl<'ranking, const SPANS: usize> ModelSpendRanking<'ranking, SPANS> {
    #[must_use]
    pub fn new(
        source: &'static str,
        narrowest_to_widest: [RankedSpan<'ranking>; SPANS],
    ) -> Option<Self> {
        let ranking = Self {
            source,
            narrowest_to_widest,
        };
        ranking.top()?;
        Some(ranking)
    }

    fn top(&self) -> Option<&ModelSpend> {
        self.narrowest_to_widest.last()?.models.model_spends.first()
    }

    fn ranked_models(&self) -> Vec<&str> {
        self.narrowest_to_widest
            .iter()
            .rev()
            .flat_map(|span| {
                span.models
                    .model_spends
                    .iter()
                    .map(|spend| spend.model.as_str())
            })
            .fold(Vec::new(), |mut ranked, model| {
                if !ranked.contains(&model) {
                    ranked.push(model);
                }
                ranked
            })
    }

    #[must_use]
    pub fn hover_card(&self) -> Vec<Section> {
        let ranked = self.ranked_models();
        let listed = &ranked[..ranked.len().min(LISTED_MODELS)];
        let other = TableRecord::with_cells(
            "other",
            self.narrowest_to_widest.map(|span| {
                let unlisted = usd(span
                    .models
                    .model_spends
                    .iter()
                    .filter(|spend| !listed.contains(&spend.model.as_str()))
                    .map(|spend| *spend.cost.amount())
                    .sum());
                ValueCell::from(Quantity::spend(unlisted))
            }),
        );
        vec![Section::new(
            SectionTitle::captioned("Spend by Model", self.source),
            headed_table(
                self.narrowest_to_widest
                    .map(|span| ColumnHeading::titled(span.heading)),
                listed
                    .iter()
                    .map(|model| {
                        TableRecord::with_cells(
                            *model,
                            self.narrowest_to_widest.map(|span| {
                                Quantity::spend(
                                    span.models
                                        .model_cost(model)
                                        .unwrap_or_else(|| usd(Decimal::ZERO)),
                                )
                                .into()
                            }),
                        )
                    })
                    .chain((ranked.len() > LISTED_MODELS).then_some(other)),
            ),
        )]
    }

    #[must_use]
    pub fn top_model_share(&self) -> Vec<Section> {
        let top = self
            .top()
            .map(|spend| spend.model.clone())
            .unwrap_or_default();
        let span_shares = self.narrowest_to_widest.iter().filter_map(|span| {
            let cost = span.models.model_cost(&top).filter(Money::is_positive)?;
            let total = span.models.total();
            let share = (cost.amount() / total.amount()).to_f64()?;
            Some(LabeledValue::new(
                span.heading,
                format!(
                    "{cost} of {total}, {}",
                    percent_text(Ratio::new::<ratio>(share))
                ),
            ))
        });
        vec![Section::new(
            SectionTitle::captioned(top.clone(), self.source),
            dictionary_table(span_shares),
        )]
    }
}

pub struct MostUsedModel<'model, const SPANS: usize, Source: SnapshotSource> {
    pub ranking: ModelSpendRanking<'model, SPANS>,
    pub source: &'model SubscribedSnapshot<Source>,
    pub refresh: IndicatorGroupInteraction,
}

impl<'model, const SPANS: usize, Source: SnapshotSource> PanelNode<'model>
    for MostUsedModel<'model, SPANS, Source>
{
    type Message = PanelMenusMessage;
    type Interaction = IndicatorGroupInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed("Most used model")
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::Sparkle(Weight::Regular).into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        self.source.hover_card_with(self.ranking.hover_card())
    }
}

impl<'model, const SPANS: usize, Source: SnapshotSource> Indicator<'model>
    for MostUsedModel<'model, SPANS, Source>
{
    type Reading = ();

    fn reading(&self) -> Held<'model, ()> {
        Held::Current(&())
    }

    fn readout(
        &self,
        _reading: &'model (),
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        IndicatorReadout {
            label: match self.ranking.top() {
                Some(spend) => ReadoutLabel::Labeled(spend.model.clone()),
                None => ReadoutLabel::Unlabeled,
            },
            ..IndicatorReadout::default()
        }
    }

    fn refresh(&self, _config: &Config) -> Refresh<PanelMenusMessage, IndicatorGroupInteraction> {
        Refresh::Interaction(self.refresh.clone())
    }
}

pub struct MostUsedSpend<'model, const SPANS: usize, Source: SnapshotSource> {
    pub ranking: ModelSpendRanking<'model, SPANS>,
    pub source: &'model SubscribedSnapshot<Source>,
    pub refresh: IndicatorGroupInteraction,
}

impl<'model, const SPANS: usize, Source: SnapshotSource> PanelNode<'model>
    for MostUsedSpend<'model, SPANS, Source>
{
    type Message = PanelMenusMessage;
    type Interaction = IndicatorGroupInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed("Most used model spend")
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::Coins(Weight::Regular).into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        self.source.hover_card_with(self.ranking.top_model_share())
    }
}

impl<'model, const SPANS: usize, Source: SnapshotSource> Indicator<'model>
    for MostUsedSpend<'model, SPANS, Source>
{
    type Reading = ();

    fn reading(&self) -> Held<'model, ()> {
        Held::Current(&())
    }

    fn readout(
        &self,
        _reading: &'model (),
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        IndicatorReadout {
            label: match self.ranking.top() {
                Some(spend) => ReadoutLabel::Labeled(spend_text(&spend.cost)),
                None => ReadoutLabel::Unlabeled,
            },
            ..IndicatorReadout::default()
        }
    }

    fn refresh(&self, _config: &Config) -> Refresh<PanelMenusMessage, IndicatorGroupInteraction> {
        Refresh::Interaction(self.refresh.clone())
    }
}
