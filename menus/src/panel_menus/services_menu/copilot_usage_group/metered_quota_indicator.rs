use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::{LabeledValue, ValueCell},
    },
    localized_text::{
        localized_quantities::{DisplayUnit, Quantity},
        localized_time::LocalizedTimeFormat,
    },
};
use sottomano_system_readings::{
    SnapshotSource,
    ai_usage_spend::{
        copilot_usage::{CopilotMetered, QuotaReset, USER_ENDPOINT},
        subscription_plan::SubscriptionPlan,
        usage_quota::Quota,
    },
};

use super::{
    CopilotAccountSource, CopilotUsageBusRequest, CopilotUsageGroup, CopilotUsageInteraction,
};
use crate::{
    group_indicators::{
        group_indicator::{GroupIndicator, PanelVisibility},
        indicator_alert::IndicatorAlert,
        indicator_drawing::{IndicatorReadout, ReadoutBadge, ReadoutGauge, ReadoutLabel},
        indicator_group_content::IndicatorListing,
    },
    panel_menus::services_menu::spend_to_level::level_from_used,
};

pub fn copilot_metered_alert(metered: &CopilotMetered, clock: Clock) -> IndicatorAlert {
    let quotas = metered.quotas(clock.utc());
    let severity =
        Quota::worst_severity(&quotas).unwrap_or_else(|| level_from_used(metered.used_share));
    IndicatorAlert::of_severity(CopilotMetered::NAME, severity).with_quota_windows(quotas)
}

pub fn copilot_metered_indicator(metered: &CopilotMetered, clock: Clock) -> GroupIndicator<'_> {
    GroupIndicator::glyph_only(
        CopilotMetered::NAME,
        Phosphor::Gauge(Weight::Regular).into(),
    )
    .with_alert(copilot_metered_alert(metered, clock))
    .with_readout(IndicatorReadout {
        label: ReadoutLabel::Unlabeled,
        gauge: ReadoutGauge::Gauged {
            fill: metered.used_share,
            live: metered.used_share,
        },
        badge: ReadoutBadge::Unbadged,
    })
    .with_panel_visibility(copilot_metered_panel_visibility(metered))
    .with_hover_card(Box::new(move |_| copilot_metered_hover_card(metered)))
}

pub fn copilot_metered_panel_visibility(metered: &CopilotMetered) -> PanelVisibility {
    if metered.used > 0.0 {
        PanelVisibility::Shown
    } else {
        PanelVisibility::Hidden
    }
}

pub fn copilot_metered_hover_card(metered: &CopilotMetered) -> Vec<Section> {
    let mut subscription_rows = Vec::new();
    if let SubscriptionPlan::Named(plan) = &metered.plan {
        subscription_rows.push(LabeledValue::new("Plan", plan.as_str()));
    }
    subscription_rows.push(LabeledValue::new("Source", USER_ENDPOINT));
    let mut reset_rows = Vec::new();
    if let QuotaReset::At(at) = metered.reset {
        reset_rows.push(LabeledValue::new(
            "Resets",
            ValueCell::Time {
                at,
                format: LocalizedTimeFormat::Date,
            },
        ));
    }
    vec![
        Section::new("Subscription", dictionary_table(subscription_rows)),
        Section::new(
            metered.quota.clone(),
            dictionary_table(
                [
                    LabeledValue::new(
                        "Used",
                        Quantity::measured(metered.used, DisplayUnit::Unitless, 2),
                    ),
                    LabeledValue::new(
                        "Used Share",
                        Quantity::share(metered.used_share).decimals(2),
                    ),
                    LabeledValue::new(
                        "Remaining",
                        Quantity::measured(metered.remaining, DisplayUnit::Unitless, 2),
                    ),
                    LabeledValue::new("Limit", Quantity::count(metered.limit)),
                ]
                .into_iter()
                .chain(reset_rows),
            ),
        ),
    ]
}

impl CopilotUsageGroup {
    pub(super) fn metered_quota_listing(&self, clock: Clock) -> IndicatorListing<'_> {
        self.metered
            .indicator_listing(
                |held_snapshot| vec![copilot_metered_indicator(held_snapshot, clock)],
                Phosphor::Gauge(Weight::Regular).into(),
            )
            .map_indicators(|row| self.wired_metered_indicator(row))
    }

    pub(super) fn wired_metered_indicator<'view>(
        &'view self,
        metered_row: GroupIndicator<'view>,
    ) -> GroupIndicator<'view> {
        metered_row
            .with_hover_card(Box::new(move |_| {
                self.metered
                    .sections_described_by(copilot_metered_hover_card)
            }))
            .refreshed_by(CopilotUsageInteraction::OnBuses(
                CopilotUsageBusRequest::Refresh(CopilotAccountSource::Metered),
            ))
    }
}
