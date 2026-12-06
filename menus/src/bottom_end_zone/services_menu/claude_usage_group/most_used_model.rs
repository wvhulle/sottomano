use sottomano_system_readings::ai_usage_spend::claude_usage::SubscriptionCoverage;

use super::ClaudeUsageGroup;
use crate::bottom_end_zone::services_menu::most_used_model::{ModelSpendRanking, RankedSpan};

impl ClaudeUsageGroup {
    pub(super) fn billed_model_ranking(&self) -> Option<ModelSpendRanking<'_, 3>> {
        self.models
            .get()
            .filter(|models| models.subscription_coverage == SubscriptionCoverage::Uncovered)
            .and(self.model_ranking())
    }

    pub(super) fn model_ranking(&self) -> Option<ModelSpendRanking<'_, 3>> {
        let models = self.models.get()?;
        ModelSpendRanking::new(
            "ccusage, local Claude Code logs, API list prices",
            [
                RankedSpan {
                    heading: "Today",
                    models: &models.today,
                },
                RankedSpan {
                    heading: "Week",
                    models: &models.week,
                },
                RankedSpan {
                    heading: "Month",
                    models: &models.month,
                },
            ],
        )
    }
}
