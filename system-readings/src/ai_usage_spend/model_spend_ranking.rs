use std::fmt::{Display, Formatter, Result as FmtResult};

use crate::ai_usage_spend::{
    spend_money::{Money, usd},
    token_quantities::TokenCount,
};

#[derive(Debug, Clone, PartialEq)]
pub struct ModelSpend {
    pub model: String,
    pub cost: Money,
    pub tokens: TokenCount,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct ModelRanking {
    pub model_spends: Vec<ModelSpend>,
}

impl ModelRanking {
    #[must_use]
    pub fn total(&self) -> Money {
        usd(self
            .model_spends
            .iter()
            .map(|spend| *spend.cost.amount())
            .sum())
    }

    #[must_use]
    pub fn model_cost(&self, model: &str) -> Option<Money> {
        self.model_spends
            .iter()
            .find(|spend| spend.model == model)
            .map(|spend| spend.cost)
    }
}

impl FromIterator<ModelSpend> for ModelRanking {
    fn from_iter<I: IntoIterator<Item = ModelSpend>>(spends: I) -> Self {
        let mut merged = spends
            .into_iter()
            .fold(Vec::<ModelSpend>::new(), |mut merged, spend| {
                match merged
                    .iter_mut()
                    .find(|existing| existing.model == spend.model)
                {
                    Some(existing) => {
                        existing.cost = usd(existing.cost.amount() + spend.cost.amount());
                        existing.tokens = existing.tokens + spend.tokens;
                    }
                    None => merged.push(spend),
                }
                merged
            });
        merged.sort_by(|left_spend, right_spend| {
            right_spend.cost.amount().cmp(left_spend.cost.amount())
        });
        Self {
            model_spends: merged,
        }
    }
}

impl Display for ModelRanking {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        let names: Vec<&str> = self
            .model_spends
            .iter()
            .map(|spend| spend.model.as_str())
            .collect();
        write!(formatter, "{}", names.join(", "))
    }
}
