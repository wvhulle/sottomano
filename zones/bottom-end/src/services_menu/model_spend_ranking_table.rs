use rust_decimal::prelude::ToPrimitive;
use sottomano_surfaces::{
    hover_cards::{
        hover_card_body::{Caption, SectionBody, SectionContent, dictionary_table, headed_table},
        keyed_record_table::{ColumnHeading, TableRecord},
        value_cells::{LabeledValue, ValueCell},
    },
    localized_text::{amount_text::percent_text, localized_quantities::Quantity},
};
use sottomano_system_readings::ai_usage_spend::{
    model_spend_ranking::{ModelRanking, ModelSpend},
    spend_money::{Money, usd},
};
use uom::si::{f64::Ratio, ratio::ratio};

const LISTED_MODELS: usize = 6;

#[derive(Debug, Clone)]
pub struct RankedSpan {
    pub heading: &'static str,
    pub models: ModelRanking,
}

#[derive(Debug, Clone)]
pub struct ModelSpendRanking<const SPANS: usize> {
    source: &'static str,
    narrowest_to_widest: [RankedSpan; SPANS],
}

impl<const SPANS: usize> ModelSpendRanking<SPANS> {
    #[must_use]
    pub fn new(source: &'static str, narrowest_to_widest: [RankedSpan; SPANS]) -> Option<Self> {
        let ranking = Self {
            source,
            narrowest_to_widest,
        };
        ranking.top()?;
        Some(ranking)
    }

    pub(super) fn top(&self) -> Option<&ModelSpend> {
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
    pub fn top_model_share(&self) -> SectionBody {
        let top = self
            .top()
            .map(|spend| spend.model.clone())
            .unwrap_or_default();
        let span_shares: Vec<LabeledValue> = self
            .narrowest_to_widest
            .iter()
            .filter_map(|span| {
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
            })
            .collect();
        if span_shares.is_empty() {
            return SectionBody {
                caption: Caption::Uncaptioned,
                content: SectionContent::Paragraph("no usage in these spans".into()),
            };
        }
        SectionBody {
            caption: Caption::Captioned(self.source.into()),
            content: SectionContent::Table(dictionary_table(span_shares)),
        }
    }
}

impl<const SPANS: usize> ModelSpendRanking<SPANS> {
    fn span_cells(
        &self,
        included: impl Fn(&ModelSpend) -> bool,
        cell_quantity: &impl Fn(&[&ModelSpend]) -> Quantity,
    ) -> [ValueCell; SPANS] {
        self.narrowest_to_widest.each_ref().map(|span| {
            let spends: Vec<&ModelSpend> = span
                .models
                .model_spends
                .iter()
                .filter(|spend| included(spend))
                .collect();
            ValueCell::from(cell_quantity(&spends))
        })
    }

    fn per_model_table(&self, cell_quantity: impl Fn(&[&ModelSpend]) -> Quantity) -> SectionBody {
        let ranked = self.ranked_models();
        let listed = &ranked[..ranked.len().min(LISTED_MODELS)];
        let other = TableRecord::with_cells(
            "other",
            self.span_cells(
                |spend| !listed.contains(&spend.model.as_str()),
                &cell_quantity,
            ),
        );
        SectionBody {
            caption: Caption::Captioned(self.source.into()),
            content: SectionContent::Table(headed_table(
                self.narrowest_to_widest
                    .each_ref()
                    .map(|span| ColumnHeading::titled(span.heading)),
                listed
                    .iter()
                    .map(|model| {
                        TableRecord::with_cells(
                            *model,
                            self.span_cells(|spend| spend.model == *model, &cell_quantity),
                        )
                    })
                    .chain((ranked.len() > LISTED_MODELS).then_some(other)),
            )),
        }
    }

    #[must_use]
    pub fn token_table(&self) -> SectionBody {
        self.per_model_table(|spends| {
            Quantity::tokens(spends.iter().map(|spend| spend.tokens).sum())
        })
    }
}

impl<const SPANS: usize> From<&ModelSpendRanking<SPANS>> for SectionBody {
    fn from(model_spend_ranking: &ModelSpendRanking<SPANS>) -> Self {
        model_spend_ranking.per_model_table(|spends| {
            Quantity::spend(usd(spends.iter().map(|spend| *spend.cost.amount()).sum()))
        })
    }
}
