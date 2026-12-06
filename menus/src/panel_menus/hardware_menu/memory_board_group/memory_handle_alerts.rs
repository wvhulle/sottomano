use chrono::Locale;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity},
};

use super::{MemoryBoardGroup, memory_usage::memory_alert};
use crate::group_indicators::panel_node::NodeAlerts;

impl MemoryBoardGroup {
    #[must_use]
    pub fn handle_alerts(&self, locale: Locale, clock: Clock) -> NodeAlerts {
        let memory_alert = self.memory.get().map(|memory| memory_alert(memory, locale));
        memory_alert
            .into_iter()
            .map(|alert| {
                alert.node_alerts(
                    IndicatorGroupIdentity::sole(IndicatorGroupFamily::MemoryBoard),
                    locale,
                    clock,
                )
            })
            .collect()
    }
}
