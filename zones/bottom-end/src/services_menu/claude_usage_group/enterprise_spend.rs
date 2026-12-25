use std::iter::once;

use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{Element, Subscription};
use sottomano_panel_nodes::group_indicators::{
    gauge::Gauge,
    indicator_alert::NodeAlert,
    node_tree::{
        BusLink, CardedNode, DrawPlacement, GroupState, Liveness, NodeAction, NodeStateMessage,
        NodeValue, PanelItem, PanelNode, Presence, ToastingState,
    },
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, SectionBody, dictionary_table, shown_hover_card::HoverCard},
        latest_source_value::LatestSourceValue,
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    localized_text::{amount_text::spend_text, localized_quantities::Quantity},
    shell_theme::{
        alert_recovery::ShownLook, engaged_looks::status_glyph, menu_row_metrics::menu_metrics,
        status_look::StatusLook, themed_text::panel_figures,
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
    system_protocol_clients::dbus_desktop_buses::SystemBus,
};
use sottomano_toml_config::{
    Config,
    percentage::Percentage,
    secrets::StoredSecret,
    severity::{Severity, SeverityLimits},
};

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

pub struct EnterpriseSpendRow {
    pub spend: LatestSourceValue<ClaudeEnterpriseSpendSource>,
    pub organization: LatestSourceValue<ClaudeOrganizationSource>,
    pub credentials: StoredSecret,
    pub state: ToastingState,
    pub system_bus: BusLink<SystemBus>,
}

#[derive(Debug, Clone)]
pub enum EnterpriseSpendMessage {
    Spend(Result<ClaudeEnterpriseSpend, <ClaudeEnterpriseSpendSource as Source>::SourceError>),
    Organization(Result<ClaudeOrganization, <ClaudeOrganizationSource as Source>::SourceError>),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for EnterpriseSpendMessage {
    fn from(message: NodeStateMessage) -> Self {
        EnterpriseSpendMessage::State(message)
    }
}

impl EnterpriseSpendRow {
    pub fn presence(&self) -> Presence {
        NodeValue::from(&self.spend).presence(enterprise_presence)
    }

    fn status_look(&self, config: &Config, clock: Clock) -> StatusLook {
        StatusLook {
            severity: self.spend.get().map_or(Severity::Normal, |reading| {
                enterprise_severity(reading, config.panel_menus.services.budget_used, clock)
            }),
            ..StatusLook::default()
        }
    }

    fn value_view<'node>(
        &'node self,
        config: &'node Config,
        look: ShownLook,
    ) -> Element<'node, EnterpriseSpendMessage> {
        NodeValue::from(&self.spend).view(config, |spend| match spend.limit {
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
        })
    }
}

impl PanelNode for EnterpriseSpendRow {
    type Message = EnterpriseSpendMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, EnterpriseSpendMessage> {
        fn icon_view<'node>(
            config: &Config,
            look: ShownLook,
        ) -> Element<'node, EnterpriseSpendMessage> {
            status_glyph(
                Phosphor::Buildings(Weight::Regular).into(),
                look,
                config.theme.font.icon_size_px,
            )
        }

        let look = self
            .state
            .indicator
            .recovery
            .shown_look(self.status_look(config, clock), clock);
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config, look))
                    .value(self.value_view(config, look))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(icon_view(config, look))
                .value(self.value_view(config, look))
                .view(&self.state.indicator, parent_state, config),
            DrawPlacement::Handle(_) => self.value_view(config, look),
        }
    }

    fn update(
        &mut self,
        message: EnterpriseSpendMessage,
        config: &Config,
        clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<EnterpriseSpendMessage> {
        match message {
            EnterpriseSpendMessage::Spend(delivery) => {
                self.spend.receive(delivery, clock);
                let Some(spend) = self.spend.get() else {
                    return NodeAction::None;
                };
                let alert = NodeAlert::quota_pace(
                    enterprise_severity(spend, config.panel_menus.services.budget_used, clock),
                    spend.quotas(clock.utc()),
                );
                self.state
                    .raised(&alert, &self.name(), config, clock, parent_state)
            }
            EnterpriseSpendMessage::Organization(delivery) => {
                self.organization.receive(delivery, clock);
                NodeAction::None
            }
            EnterpriseSpendMessage::State(message) => {
                self.system_bus.adopt(&message);
                self.state.update(message, parent_state)
            }
        }
    }

    fn subscription(
        &self,
        _config: &Config,
        parent_state: Self::ParentState<'_>,
    ) -> Subscription<EnterpriseSpendMessage> {
        let StoredSecret::Present(credentials) = &self.credentials else {
            return Subscription::none();
        };
        let spend_feed = || {
            self.system_bus
                .subscription(|bus| {
                    source_subscription(ClaudeEnterpriseSpendSource {
                        system_bus: bus,
                        key_file: credentials.clone(),
                    })
                })
                .map(EnterpriseSpendMessage::Spend)
        };
        match self.state.liveness(parent_state) {
            Liveness::Closed => Subscription::none(),
            Liveness::Shown => spend_feed(),
            Liveness::Open => Subscription::batch([
                spend_feed(),
                self.system_bus
                    .subscription(|bus| {
                        source_subscription(ClaudeOrganizationSource {
                            system_bus: bus,
                            key_file: credentials.clone(),
                        })
                    })
                    .map(EnterpriseSpendMessage::Organization),
            ]),
        }
    }
}

impl CardedNode for EnterpriseSpendRow {
    fn name(&self) -> NodeName {
        NodeName::fixed(ClaudeEnterpriseSpendSource::NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let sections: Vec<Section> = {
            once(self.spend.section(claude_enterprise_section))
                .chain(once(self.organization.section(claude_organization_section)))
                .collect()
        };
        self.gestures(config, from_parent).hover_card(sections)
    }
}
