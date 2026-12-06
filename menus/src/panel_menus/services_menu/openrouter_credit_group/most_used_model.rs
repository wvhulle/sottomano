use super::OpenRouterCreditGroup;
use crate::{
    group_indicators::panel_node::Presence,
    panel_menus::services_menu::{
        most_used_model::{ModelSpendRanking, RankedSpan},
        openrouter_credit_group::credit_spend::spend_panel_visibility,
    },
};

impl OpenRouterCreditGroup {
    pub(super) fn model_ranking(&self) -> Option<ModelSpendRanking<'_, 3>> {
        let spend = self
            .spend
            .get()
            .filter(|spend| spend_panel_visibility(spend) == Presence::Listed)?;
        ModelSpendRanking::new(
            "OpenRouter analytics, per local calendar span",
            [
                RankedSpan {
                    heading: "Today",
                    models: &spend.today.models,
                },
                RankedSpan {
                    heading: "Week",
                    models: &spend.week.models,
                },
                RankedSpan {
                    heading: "Month",
                    models: &spend.month.models,
                },
            ],
        )
    }
}
