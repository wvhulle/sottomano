use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    localized_text::{amount_text::spend_text, localized_quantities::Quantity},
};
use sottomano_system_readings::{
    SnapshotSource,
    ai_usage_spend::{
        claude_usage::{ClaudeEnterpriseSpend, ClaudeOrganization, ExtraStatus, SpendLimit},
        usage_quota::Quota,
    },
};
use sottomano_toml_config::Config;

use super::{ClaudeUsageBusRequest, ClaudeUsageGroup, ClaudeUsageInteraction, ClaudeUsageMessage};
use crate::{
    group_indicators::{
        indicator_alert::IndicatorAlert,
        indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutBadge, ReadoutGauge, ReadoutLabel},
        panel_node::{ErasedNode, Held, Indicator, PanelNode, Presence, Refresh, SharedSource},
    },
    panel_menus::services_menu::spend_to_level::level_from_used,
};

pub fn claude_enterprise_alert(spend: &ClaudeEnterpriseSpend, clock: Clock) -> IndicatorAlert {
    let quota_windows = spend.quotas(clock.utc());
    let severity =
        Quota::worst_severity(&quota_windows).unwrap_or_else(|| level_from_used(spend.used_share));
    IndicatorAlert::of_severity(ClaudeEnterpriseSpend::NAME, severity)
        .with_quota_windows(quota_windows)
}

pub fn claude_enterprise_hover_card(spend: &ClaudeEnterpriseSpend) -> Vec<Section> {
    let mut credit_rows = extra_status_rows(&spend.status);
    credit_rows.push(LabeledValue::new(
        "Used This Month",
        Quantity::spend(spend.used),
    ));
    if let SpendLimit::Capped(limit) = spend.limit {
        credit_rows.push(LabeledValue::new("Monthly Limit", Quantity::spend(limit)));
        credit_rows.push(LabeledValue::new(
            "Percent Used",
            Quantity::share(spend.used_share).decimals(2),
        ));
    }
    vec![Section::new("Usage Credits", dictionary_table(credit_rows))]
}

pub(crate) fn extra_status_rows(status: &ExtraStatus) -> Vec<LabeledValue> {
    match status {
        ExtraStatus::Enabled => vec![LabeledValue::new("Status", "enabled")],
        ExtraStatus::Disabled => vec![LabeledValue::new("Status", "disabled")],
        ExtraStatus::DisabledBecause(reason) => vec![
            LabeledValue::new("Status", "disabled"),
            LabeledValue::new("Reason", reason.as_str()),
        ],
    }
}

pub fn claude_organization_sections(claude_organization: &ClaudeOrganization) -> Vec<Section> {
    vec![Section::new(
        "Subscription",
        dictionary_table([
            LabeledValue::new("Organization", claude_organization.organization.as_str()),
            LabeledValue::new("Seat Tier", claude_organization.seat_tier.as_str()),
            LabeledValue::new(
                "Subscription Status",
                claude_organization.subscription_status.as_str(),
            ),
        ]),
    )]
}

pub struct ClaudeEnterpriseSpendNode<'model> {
    pub group: &'model ClaudeUsageGroup,
}

impl<'model> PanelNode<'model> for ClaudeEnterpriseSpendNode<'model> {
    type Message = ClaudeUsageMessage;
    type Interaction = ClaudeUsageInteraction;
    type Child = ErasedNode<'model>;

    fn name(&self) -> NodeName {
        NodeName::fixed(ClaudeEnterpriseSpend::NAME)
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::Buildings(Weight::Regular).into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<ErasedNode<'model>> {
        let group = self.group;
        group
            .enterprise_spend
            .sections_described_by(claude_enterprise_hover_card)
            .into_iter()
            .chain(
                group
                    .organization
                    .sections_described_by(claude_organization_sections),
            )
            .map(ErasedNode::from)
            .chain([SharedSource::listed(ClaudeOrganization::NAME, move || {
                group.organization_card_sources()
            })])
            .collect()
    }
}

impl<'model> Indicator<'model> for ClaudeEnterpriseSpendNode<'model> {
    type Reading = ClaudeEnterpriseSpend;

    fn reading(&self) -> Held<'model, ClaudeEnterpriseSpend> {
        Held::from(&self.group.enterprise_spend)
    }

    fn listed(&self, spend: &'model ClaudeEnterpriseSpend) -> Presence {
        match spend.limit {
            SpendLimit::Capped(_) => Presence::Listed,
            SpendLimit::Uncapped if spend.used.is_positive() => Presence::Listed,
            SpendLimit::Uncapped => Presence::Unlisted,
        }
    }

    fn readout(
        &self,
        spend: &'model ClaudeEnterpriseSpend,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        IndicatorReadout {
            label: ReadoutLabel::Labeled(format!("{} month", spend_text(&spend.used))),
            gauge: match spend.limit {
                SpendLimit::Capped(_) => ReadoutGauge::Gauged {
                    fill: spend.used_share,
                    live: spend.used_share,
                },
                SpendLimit::Uncapped => ReadoutGauge::Ungauged,
            },
            badge: ReadoutBadge::Unbadged,
        }
    }

    fn alert(
        &self,
        spend: &'model ClaudeEnterpriseSpend,
        _config: &'model Config,
        clock: Clock,
    ) -> IndicatorAlert {
        claude_enterprise_alert(spend, clock)
    }

    fn refresh(&self, _config: &Config) -> Refresh<ClaudeUsageMessage, ClaudeUsageInteraction> {
        Refresh::Interaction(ClaudeUsageInteraction::OnBuses(
            ClaudeUsageBusRequest::RefreshEnterpriseSpend,
        ))
    }
}
