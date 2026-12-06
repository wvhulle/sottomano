use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::NodeName,
    localized_text::{localized_quantities::Quantity, localized_time::LocalizedTimeFormat},
};
use sottomano_system_readings::{
    SnapshotSource,
    ai_usage_spend::{
        copilot_usage::{CopilotFree, QuotaReset, USER_ENDPOINT},
        subscription_plan::SubscriptionPlan,
    },
};
use sottomano_toml_config::{Config, severity::Severity};

use super::{
    CopilotAccountSource, CopilotUsageBusRequest, CopilotUsageGroup, CopilotUsageInteraction,
    CopilotUsageMessage,
};
use crate::group_indicators::{
    indicator_alert::IndicatorAlert,
    indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutLabel},
    panel_node::{Held, Indicator, PanelNode, Refresh},
};

pub fn copilot_free_hover_card(free: &CopilotFree) -> Vec<Section> {
    let mut subscription_rows = Vec::new();
    if let SubscriptionPlan::Named(plan) = &free.plan {
        subscription_rows.push(LabeledValue::new("Plan", plan.as_str()));
    }
    subscription_rows.push(LabeledValue::new("Source", USER_ENDPOINT));
    let mut reset_rows = Vec::new();
    if let QuotaReset::At(at) = free.reset {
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
            "Remaining",
            dictionary_table(
                [
                    LabeledValue::new("Chat", Quantity::count(free.chat)),
                    LabeledValue::new("Completions", Quantity::count(free.completions)),
                ]
                .into_iter()
                .chain(reset_rows),
            ),
        ),
    ]
}

pub struct CopilotFreeQuota<'model> {
    pub group: &'model CopilotUsageGroup,
}

impl<'model> PanelNode<'model> for CopilotFreeQuota<'model> {
    type Message = CopilotUsageMessage;
    type Interaction = CopilotUsageInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed(CopilotFree::NAME)
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::ChatCircleDots(Weight::Regular).into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        self.group
            .free
            .sections_described_by(copilot_free_hover_card)
    }
}

impl<'model> Indicator<'model> for CopilotFreeQuota<'model> {
    type Reading = CopilotFree;

    fn reading(&self) -> Held<'model, CopilotFree> {
        Held::from(&self.group.free)
    }

    fn readout(
        &self,
        free: &'model CopilotFree,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        IndicatorReadout {
            label: ReadoutLabel::Labeled(format!("{} chats", free.chat)),
            ..IndicatorReadout::default()
        }
    }

    fn alert(
        &self,
        free: &'model CopilotFree,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorAlert {
        IndicatorAlert::of_severity(
            CopilotFree::NAME,
            if free.chat <= 5 {
                Severity::Critical
            } else if free.chat <= 20 {
                Severity::Warning
            } else {
                Severity::Normal
            },
        )
    }

    fn refresh(&self, _config: &Config) -> Refresh<CopilotUsageMessage, CopilotUsageInteraction> {
        Refresh::Interaction(CopilotUsageInteraction::OnBuses(
            CopilotUsageBusRequest::Refresh(CopilotAccountSource::Free),
        ))
    }
}
