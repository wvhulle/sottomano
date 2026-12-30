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
        hover_card_body::{Caption, SectionBody, SectionContent, dictionary_table},
        latest_source_value::LatestSourceValue,
        value_cells::{LabeledValue, ValueCell},
    },
    localized_text::{
        localized_quantities::{DisplayUnit, Quantity},
        localized_time::LocalizedTimeFormat,
    },
    shell_theme::{engaged_looks::status_glyph, status_look::StatusLook},
};
use sottomano_system_readings::{
    Source,
    ai_usage_spend::{
        copilot_usage::{CopilotMetered, CopilotMeteredSource, QuotaReset, USER_ENDPOINT},
        subscription_plan::SubscriptionPlan,
        usage_quota::Quota,
    },
};
use sottomano_toml_config::{
    Config,
    percentage::Percentage,
    secrets::StoredSecret,
    severity::{Severity, SeverityLimits},
};

use super::{CopilotIndicatorMessage, CopilotUsageGroup, CopilotUsageInput};
use crate::services_menu::spend_to_level::level_from_used;

fn metered_severity(
    metered: &CopilotMetered,
    budget_used: SeverityLimits<Percentage>,
    clock: Clock,
) -> Severity {
    Quota::worst_severity(&metered.quotas(clock.utc()))
        .unwrap_or_else(|| level_from_used(metered.used_share, budget_used))
}

pub fn copilot_metered_section(metered: &CopilotMetered) -> SectionBody {
    let plan_row = match &metered.plan {
        SubscriptionPlan::Named(plan) => Some(LabeledValue::new("Plan", plan.as_str())),
        SubscriptionPlan::Unnamed => None,
    };
    let reset_row = match metered.reset {
        QuotaReset::At(at) => Some(LabeledValue::new(
            "Resets",
            ValueCell::Time {
                at,
                format: LocalizedTimeFormat::Date,
            },
        )),
        QuotaReset::Unannounced => None,
    };
    SectionBody {
        caption: Caption::Captioned(format!("{}, from {USER_ENDPOINT}", metered.quota)),
        content: SectionContent::Table(dictionary_table(
            plan_row
                .into_iter()
                .chain([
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
                ])
                .chain(reset_row),
        )),
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CopilotMeteredSection {
    Quota,
}

pub struct CopilotMeteredQuota {
    pub state: ChildState,
    pub metered: LatestSourceValue<CopilotMeteredSource>,
    pub sections: BTreeMap<CopilotMeteredSection, SectionNode<CopilotMeteredQuota>>,
}

impl From<&StoredSecret> for CopilotMeteredQuota {
    fn from(stored_secret: &StoredSecret) -> Self {
        Self {
            state: ChildState::default(),
            metered: LatestSourceValue::keyed_by_secret(stored_secret),
            sections: BTreeMap::from([(
                CopilotMeteredSection::Quota,
                SectionNode::<CopilotMeteredQuota>::listed(
                    CopilotMeteredSource::NAME,
                    |node, _input, _config, _clock| node.metered.section(copilot_metered_section),
                ),
            )]),
        }
    }
}

impl CopilotMeteredQuota {
    fn status_look(&self, config: &Config, clock: Clock) -> StatusLook {
        StatusLook {
            severity: self.metered.get().map_or(Severity::Normal, |metered| {
                metered_severity(metered, config.panel_menus.services.budget_used, clock)
            }),
            ..StatusLook::default()
        }
    }
}

impl Display for CopilotMeteredQuota {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(CopilotMeteredSource::NAME)
    }
}

impl Index<CopilotMeteredSection> for CopilotMeteredQuota {
    type Output = SectionNode<CopilotMeteredQuota>;

    fn index(&self, section: CopilotMeteredSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for CopilotMeteredQuota {
    type ChildKey = CopilotMeteredSection;
    type Child = SectionNode<CopilotMeteredQuota>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = CopilotUsageInput<'parent>;
    type Message = CopilotIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = CopilotMeteredSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<CopilotUsageGroup> for CopilotMeteredQuota {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, _input: CopilotUsageInput<'_>, _clock: Clock) -> Presence {
        NodeValue::from(&self.metered).presence(|_metered| Presence::Listed)
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::Gauge(Weight::Regular).into()
    }

    fn icon<'node>(
        &'node self,
        _input: CopilotUsageInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> Element<'node, CopilotIndicatorMessage> {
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
        _input: CopilotUsageInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> ControlledValue<'node, CopilotIndicatorMessage> {
        let look = self
            .state
            .indicator()
            .recovery
            .shown_look(self.status_look(config, clock), clock);
        ControlledValue::Uncontrolled(NodeValue::from(&self.metered).view(config, |metered| {
            Gauge::new(
                metered.used_share,
                look,
                config.theme.font.icon_size_px,
                config.theme.line_widths.fill_gauges,
            )
            .into()
        }))
    }

    fn update(
        &mut self,
        message: CopilotIndicatorMessage,
        input: CopilotUsageInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ChildEvent<CopilotIndicatorMessage>> {
        let CopilotIndicatorMessage::MeteredQuota(delivery) = message else {
            return NodeAction::None;
        };
        self.metered.receive(delivery, clock);
        let Some(reading) = self.metered.get() else {
            return NodeAction::None;
        };
        self.state.raised(
            NodeAlert::quota_pace(
                metered_severity(reading, config.panel_menus.services.budget_used, clock),
                reading.quotas(clock.utc()),
            ),
            self.to_string(),
            config,
            clock,
            input.group_state,
        )
    }

    fn subscription(
        &self,
        input: CopilotUsageInput<'_>,
        liveness: Liveness,
        _config: &Config,
    ) -> Subscription<CopilotIndicatorMessage> {
        let StoredSecret::Present(gh_auth_token) = input.gh_auth_token else {
            return Subscription::none();
        };
        match liveness {
            Liveness::Closed => Subscription::none(),
            Liveness::Open | Liveness::Shown => input
                .system_bus
                .subscription(|system_bus| {
                    source_subscription(CopilotMeteredSource {
                        system_bus,
                        key_file: gh_auth_token.clone(),
                    })
                })
                .map(CopilotIndicatorMessage::MeteredQuota),
        }
    }
}
