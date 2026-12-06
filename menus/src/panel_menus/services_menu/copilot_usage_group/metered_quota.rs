use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::NodeName,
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
use sottomano_toml_config::Config;

use super::{
    CopilotAccountSource, CopilotUsageBusRequest, CopilotUsageGroup, CopilotUsageInteraction,
    CopilotUsageMessage,
};
use crate::{
    group_indicators::{
        indicator_alert::IndicatorAlert,
        indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutGauge},
        panel_node::{Held, Indicator, PanelNode, Refresh},
    },
    panel_menus::services_menu::spend_to_level::level_from_used,
};

pub fn copilot_metered_alert(metered: &CopilotMetered, clock: Clock) -> IndicatorAlert {
    let quotas = metered.quotas(clock.utc());
    let severity =
        Quota::worst_severity(&quotas).unwrap_or_else(|| level_from_used(metered.used_share));
    IndicatorAlert::of_severity(CopilotMetered::NAME, severity).with_quota_windows(quotas)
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

pub struct CopilotMeteredQuota<'model> {
    pub group: &'model CopilotUsageGroup,
}

impl<'model> PanelNode<'model> for CopilotMeteredQuota<'model> {
    type Message = CopilotUsageMessage;
    type Interaction = CopilotUsageInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed(CopilotMetered::NAME)
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::Gauge(Weight::Regular).into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        self.group
            .metered
            .sections_described_by(copilot_metered_hover_card)
    }
}

impl<'model> Indicator<'model> for CopilotMeteredQuota<'model> {
    type Reading = CopilotMetered;

    fn reading(&self) -> Held<'model, CopilotMetered> {
        Held::from(&self.group.metered)
    }

    fn readout(
        &self,
        metered: &'model CopilotMetered,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        IndicatorReadout {
            gauge: ReadoutGauge::Gauged {
                fill: metered.used_share,
                live: metered.used_share,
            },
            ..IndicatorReadout::default()
        }
    }

    fn alert(
        &self,
        metered: &'model CopilotMetered,
        _config: &'model Config,
        clock: Clock,
    ) -> IndicatorAlert {
        copilot_metered_alert(metered, clock)
    }

    fn refresh(&self, _config: &Config) -> Refresh<CopilotUsageMessage, CopilotUsageInteraction> {
        Refresh::Interaction(CopilotUsageInteraction::OnBuses(
            CopilotUsageBusRequest::Refresh(CopilotAccountSource::Metered),
        ))
    }
}
