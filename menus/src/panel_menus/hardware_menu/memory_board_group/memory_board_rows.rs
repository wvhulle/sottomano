use chrono::Locale;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity},
};

use super::{
    MemoryBoardGroup,
    memory_usage_row::{MEMORY_USAGE_GLYPH, memory_alert, memory_indicator},
};
use crate::group_indicators::{group_indicator::GroupIndicator, panel_node::NodeAlerts};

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

    pub(super) fn memory_usage_headline(&self, locale: Locale) -> GroupIndicator<'_> {
        self.memory_usage_indicator(self.memory.indicator(
            |held_snapshot| memory_indicator(held_snapshot, locale),
            MEMORY_USAGE_GLYPH.into(),
        ))
        .with_headline_glyph(Phosphor::Database(Weight::Regular).into())
    }
}
