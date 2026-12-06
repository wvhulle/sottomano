use super::CopilotUsageGroup;
use crate::{
    bottom_end_zone::services_menu::{
        copilot_usage_group::cli_spend::copilot_ccusage_panel_visibility,
        most_used_model::{ModelSpendRanking, RankedSpan},
    },
    group_indicators::node_tree::Presence,
};

impl CopilotUsageGroup {
    pub(super) fn model_ranking(&self) -> Option<ModelSpendRanking<'_, 1>> {
        let cli = self
            .cli
            .get()
            .filter(|ccusage| copilot_ccusage_panel_visibility(ccusage) == Presence::Listed)?;
        ModelSpendRanking::new(
            "ccusage, local Copilot CLI session data",
            [RankedSpan {
                heading: "Month",
                models: &cli.period.usage.models,
            }],
        )
    }
}
