use chrono::Locale;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity},
};

use super::{
    MemoryBoardGroup, MemoryBoardInteraction,
    memory_growth_indicator::memory_growth_alert,
    memory_usage_indicator::{MEMORY_USAGE_GLYPH, memory_alert, memory_indicator},
};
use crate::group_indicators::{
    group_indicator::GroupIndicator,
    indicator_group_content::{IndicatorGroupContent, IndicatorGroupExpansionMessage},
    panel_node::NodeAlerts,
};

impl MemoryBoardGroup {
    #[must_use]
    pub fn handle_alerts(&self, locale: Locale, clock: Clock) -> NodeAlerts {
        let memory_alert = self.memory.get().map(|memory| memory_alert(memory, locale));
        let growth_alert = self
            .memory_growth
            .get()
            .map(|growth| memory_growth_alert(growth, locale));
        memory_alert
            .into_iter()
            .chain(growth_alert)
            .map(|alert| {
                alert.node_alerts(
                    IndicatorGroupIdentity::sole(IndicatorGroupFamily::MemoryBoard),
                    MemoryBoardInteraction::Expansion(IndicatorGroupExpansionMessage::Expand),
                    locale,
                    clock,
                )
            })
            .collect()
    }

    pub fn group_content(&self, locale: Locale) -> IndicatorGroupContent<'_> {
        let headline_indicator = self.memory_usage_headline(locale);
        let indicator_listing = move || {
            [
                self.memory_usage_listing(locale),
                self.memory_growth_listing(locale),
                self.stall_pressure_listing(locale),
                self.swap_activity_listing(locale),
                self.memory_slot_listing(locale),
                self.module_temperature_listing(),
            ]
            .into_iter()
            .collect()
        };
        IndicatorGroupContent::expandable(
            IndicatorGroupFamily::MemoryBoard,
            headline_indicator,
            &self.expansion,
            MemoryBoardInteraction::Expansion,
            indicator_listing,
        )
    }

    fn memory_usage_headline(&self, locale: Locale) -> GroupIndicator<'_> {
        self.memory_usage_indicator(self.memory.indicator(
            |held_snapshot| memory_indicator(held_snapshot, locale),
            MEMORY_USAGE_GLYPH.into(),
        ))
        .with_headline_glyph(Phosphor::Database(Weight::Regular).into())
    }
}
