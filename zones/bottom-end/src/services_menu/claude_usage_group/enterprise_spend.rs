use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::popovers::ControlledValue;
use iced::{Element, Subscription};
use sottomano_panel_nodes::group_indicators::{
    gauge::Gauge,
    indicator_alert::NodeAlert,
    node_tree::{
        ChildEvent, ChildState, IndicatorNode, Liveness, NodeAction, NodeValue, Presence,
        SectionNode, panel_node::PanelNode,
    },
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{SectionBody, dictionary_table},
        latest_source_value::LatestSourceValue,
        value_cells::LabeledValue,
    },
    localized_text::{amount_text::spend_text, localized_quantities::Quantity},
    shell_theme::{
        engaged_looks::status_glyph, status_look::StatusLook, themed_text::panel_figures,
    },
};
use sottomano_system_readings::{
    Source,
    ai_usage_spend::{
        claude_usage::{
            ClaudeEnterpriseSpend, ClaudeEnterpriseSpendSource, ClaudeOrganization,
            ClaudeOrganizationSource, ExtraStatus, SpendLimit,
        },
        usage_quota::Quota,
    },
};
use sottomano_toml_config::{
    Config,
    percentage::Percentage,
    secrets::StoredSecret,
    severity::{Severity, SeverityLimits},
};

use super::{ClaudeIndicatorMessage, ClaudeUsageGroup, ClaudeUsageInput};
use crate::services_menu::spend_to_level::level_from_used;

fn enterprise_severity(
    spend: &ClaudeEnterpriseSpend,
    budget_used: SeverityLimits<Percentage>,
    clock: Clock,
) -> Severity {
    Quota::worst_severity(&spend.quotas(clock.utc()))
        .unwrap_or_else(|| level_from_used(spend.used_share, budget_used))
}

fn enterprise_presence(spend: &ClaudeEnterpriseSpend) -> Presence {
    match spend.limit {
        SpendLimit::Capped(_) => Presence::Listed,
        SpendLimit::Uncapped if spend.used.is_positive() => Presence::Listed,
        SpendLimit::Uncapped => Presence::Unlisted,
    }
}

pub fn claude_enterprise_section(spend: &ClaudeEnterpriseSpend) -> SectionBody {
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
    SectionBody::from(dictionary_table(credit_rows))
}

pub fn extra_status_rows(status: &ExtraStatus) -> Vec<LabeledValue> {
    match status {
        ExtraStatus::Enabled => vec![LabeledValue::new("Status", "enabled")],
        ExtraStatus::Disabled => vec![LabeledValue::new("Status", "disabled")],
        ExtraStatus::DisabledBecause(reason) => vec![
            LabeledValue::new("Status", "disabled"),
            LabeledValue::new("Reason", reason.as_str()),
        ],
    }
}

pub fn claude_organization_section(claude_organization: &ClaudeOrganization) -> SectionBody {
    SectionBody::from(dictionary_table([
        LabeledValue::new("Organization", claude_organization.organization.as_str()),
        LabeledValue::new("Seat Tier", claude_organization.seat_tier.as_str()),
        LabeledValue::new(
            "Subscription Status",
            claude_organization.subscription_status.as_str(),
        ),
    ]))
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EnterpriseSpendSection {
    Spend,
    Organization,
}

pub struct EnterpriseSpend {
    pub state: ChildState,
    pub spend: LatestSourceValue<ClaudeEnterpriseSpendSource>,
    pub organization: LatestSourceValue<ClaudeOrganizationSource>,
    pub sections: BTreeMap<EnterpriseSpendSection, SectionNode<EnterpriseSpend>>,
}

impl From<&StoredSecret> for EnterpriseSpend {
    fn from(stored_secret: &StoredSecret) -> Self {
        Self {
            state: ChildState::default(),
            spend: LatestSourceValue::keyed_by_secret(stored_secret),
            organization: LatestSourceValue::keyed_by_secret(stored_secret),
            sections: BTreeMap::from([
                (
                    EnterpriseSpendSection::Spend,
                    SectionNode::<EnterpriseSpend>::listed(
                        ClaudeEnterpriseSpendSource::NAME,
                        |node, _input, _config, _clock| {
                            node.spend.section(claude_enterprise_section)
                        },
                    ),
                ),
                (
                    EnterpriseSpendSection::Organization,
                    SectionNode::<EnterpriseSpend>::listed(
                        ClaudeOrganizationSource::NAME,
                        |node, _input, _config, _clock| {
                            node.organization.section(claude_organization_section)
                        },
                    ),
                ),
            ]),
        }
    }
}

impl EnterpriseSpend {
    fn status_look(&self, config: &Config, clock: Clock) -> StatusLook {
        StatusLook {
            severity: self.spend.get().map_or(Severity::Normal, |spend| {
                enterprise_severity(spend, config.panel_menus.services.budget_used, clock)
            }),
            ..StatusLook::default()
        }
    }
}

impl Display for EnterpriseSpend {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(ClaudeEnterpriseSpendSource::NAME)
    }
}

impl Index<EnterpriseSpendSection> for EnterpriseSpend {
    type Output = SectionNode<EnterpriseSpend>;

    fn index(&self, section: EnterpriseSpendSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for EnterpriseSpend {
    type ChildKey = EnterpriseSpendSection;
    type Child = SectionNode<EnterpriseSpend>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = ClaudeUsageInput<'parent>;
    type Message = ClaudeIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = EnterpriseSpendSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<ClaudeUsageGroup> for EnterpriseSpend {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, _input: ClaudeUsageInput<'_>, _clock: Clock) -> Presence {
        NodeValue::from(&self.spend).presence(enterprise_presence)
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::Buildings(Weight::Regular).into()
    }

    fn icon<'node>(
        &'node self,
        _input: ClaudeUsageInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> Element<'node, ClaudeIndicatorMessage> {
        status_glyph(
            self.node_glyph(),
            self.state
                .indicator()
                .recovery
                .shown_look(self.status_look(config, clock), clock),
            config.theme.font.icon_size_px,
        )
    }

    fn value<'node>(
        &'node self,
        _input: ClaudeUsageInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> ControlledValue<'node, ClaudeIndicatorMessage> {
        let look = self
            .state
            .indicator()
            .recovery
            .shown_look(self.status_look(config, clock), clock);
        ControlledValue::Uncontrolled(NodeValue::from(&self.spend).view(config, |spend| {
            match spend.limit {
                SpendLimit::Capped(_) => Gauge::new(
                    spend.used_share,
                    look,
                    config.theme.font.icon_size_px,
                    config.theme.line_widths.fill_gauges,
                )
                .into(),
                SpendLimit::Uncapped => panel_figures(
                    &config.theme.font,
                    format!("{} month", spend_text(&spend.used)),
                )
                .style(look.text_style())
                .into(),
            }
        }))
    }

    fn update(
        &mut self,
        message: ClaudeIndicatorMessage,
        input: ClaudeUsageInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ChildEvent<ClaudeIndicatorMessage>> {
        match message {
            ClaudeIndicatorMessage::EnterpriseSpend(delivery) => {
                self.spend.receive(delivery, clock);
                let Some(reading) = self.spend.get() else {
                    return NodeAction::None;
                };
                self.state.raised(
                    NodeAlert::quota_pace(
                        enterprise_severity(
                            reading,
                            config.panel_menus.services.budget_used,
                            clock,
                        ),
                        reading.quotas(clock.utc()),
                    ),
                    self.to_string(),
                    config,
                    clock,
                    input.group_state,
                )
            }
            ClaudeIndicatorMessage::Organization(delivery) => {
                self.organization.receive(delivery, clock);
                NodeAction::None
            }
            ClaudeIndicatorMessage::UsageWindows(_)
            | ClaudeIndicatorMessage::CcusagePeriods(_)
            | ClaudeIndicatorMessage::CcusageBlock(_) => NodeAction::None,
        }
    }

    fn subscription(
        &self,
        input: ClaudeUsageInput<'_>,
        liveness: Liveness,
        _config: &Config,
    ) -> Subscription<ClaudeIndicatorMessage> {
        let StoredSecret::Present(credentials) = input.credentials else {
            return Subscription::none();
        };
        let spend_feed = || {
            input
                .system_bus
                .subscription(|system_bus| {
                    source_subscription(ClaudeEnterpriseSpendSource {
                        system_bus,
                        key_file: credentials.clone(),
                    })
                })
                .map(ClaudeIndicatorMessage::EnterpriseSpend)
        };
        match liveness {
            Liveness::Closed => Subscription::none(),
            Liveness::Shown => spend_feed(),
            Liveness::Open => Subscription::batch([
                spend_feed(),
                input
                    .system_bus
                    .subscription(|system_bus| {
                        source_subscription(ClaudeOrganizationSource {
                            system_bus,
                            key_file: credentials.clone(),
                        })
                    })
                    .map(ClaudeIndicatorMessage::Organization),
            ]),
        }
    }
}
