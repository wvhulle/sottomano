use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    iter::once,
    ops::Index,
};

use chrono::{DateTime, Local};
use corredo::popovers::ControlledValue;
use iced::{Element, Subscription};
use sottomano_panel_nodes::group_indicators::{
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
        hover_card_body::{Caption, SectionBody, dictionary_table},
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
        ccusage_cli_reports::Period,
        claude_usage::{
            ClaudeCcusagePeriods, ClaudeCcusagePeriodsSource, ClaudeSpendThisMonth,
            ClaudeSpendThisWeek, ClaudeSpendToday,
        },
        usage_quota::Quota,
    },
};
use sottomano_toml_config::{Config, severity::Severity};

use super::{
    ClaudeIndicatorMessage, ClaudeUsageGroup, ClaudeUsageInput, ccusage_block::claude_local_logs,
};
use crate::services_menu::{
    spend_forecast_basis::{MONTH_HEADING_FORMAT, WEEK_HEADING_FORMAT, monthly_budget_entry},
    spend_to_level::level_from_cost,
    token_breakdown_rows::token_breakdown_rows,
};

fn periods_severity(periods: &ClaudeCcusagePeriods, clock: Clock) -> Severity {
    Quota::worst_severity(&periods.quotas(clock.utc()))
        .unwrap_or_else(|| level_from_cost(&periods.recent.today.usage.cost))
}

fn period_section(
    period: &Period,
    now: DateTime<Local>,
    threshold_rows: impl IntoIterator<Item = LabeledValue>,
) -> SectionBody {
    let projected = period
        .projected_cost(now)
        .map(|cost| LabeledValue::new("Projected Cost", Quantity::spend(cost)));
    SectionBody::from(dictionary_table(
        once(LabeledValue::new(
            "Cost",
            Quantity::spend(period.usage.cost),
        ))
        .chain(projected)
        .chain(threshold_rows)
        .chain(token_breakdown_rows(period.usage.tokens))
        .chain([LabeledValue::new("Models", period.usage.models.to_string())]),
    ))
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CcusagePeriodsSection {
    Today,
    ThisWeek,
    ThisMonth,
}

pub struct CcusagePeriods {
    pub state: ChildState,
    pub periods: LatestSourceValue<ClaudeCcusagePeriodsSource>,
    pub sections: BTreeMap<CcusagePeriodsSection, SectionNode<CcusagePeriods>>,
}

impl Default for CcusagePeriods {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            periods: LatestSourceValue::default(),
            sections: BTreeMap::from([
                (
                    CcusagePeriodsSection::Today,
                    SectionNode::<CcusagePeriods>::listed(
                        "Spend today",
                        |node, _input, _config, clock| {
                            node.periods.section(|reading| {
                                let now = clock.local();
                                let today = ClaudeSpendToday::from(reading);
                                SectionBody {
                                    caption: Caption::Captioned(
                                        "Estimated by ccusage from local Claude Code logs at API \
                                         list prices; projected at the cost per hour so far."
                                            .into(),
                                    ),
                                    ..period_section(&today.period, now, [])
                                }
                            })
                        },
                    ),
                ),
                (
                    CcusagePeriodsSection::ThisWeek,
                    SectionNode::<CcusagePeriods>::listed(
                        "Spend this week",
                        |node, _input, _config, clock| {
                            node.periods.section(|reading| {
                                let now = clock.local();
                                let week = ClaudeSpendThisWeek::from(reading);
                                SectionBody {
                                    caption: Caption::Captioned(
                                        week.period
                                            .span
                                            .since
                                            .format(WEEK_HEADING_FORMAT)
                                            .to_string(),
                                    ),
                                    ..period_section(&week.period, now, [])
                                }
                            })
                        },
                    ),
                ),
                (
                    CcusagePeriodsSection::ThisMonth,
                    SectionNode::<CcusagePeriods>::listed(
                        "Spend this month",
                        |node, _input, _config, clock| {
                            node.periods.section(|reading| {
                                let now = clock.local();
                                let month = ClaudeSpendThisMonth::from(reading);
                                SectionBody {
                                    caption: Caption::Captioned(
                                        month
                                            .period
                                            .span
                                            .since
                                            .format(MONTH_HEADING_FORMAT)
                                            .to_string(),
                                    ),
                                    ..period_section(
                                        &month.period,
                                        now,
                                        [monthly_budget_entry(
                                            &month.budget,
                                            once(month.period.usage.cost)
                                                .chain(month.period.projected_cost(now)),
                                        )],
                                    )
                                }
                            })
                        },
                    ),
                ),
            ]),
        }
    }
}

impl CcusagePeriods {
    fn status_look(&self, clock: Clock) -> StatusLook {
        StatusLook {
            severity: self
                .periods
                .get()
                .map_or(Severity::Normal, |reading| periods_severity(reading, clock)),
            ..StatusLook::default()
        }
    }
}

impl Display for CcusagePeriods {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(ClaudeCcusagePeriodsSource::NAME)
    }
}

impl Index<CcusagePeriodsSection> for CcusagePeriods {
    type Output = SectionNode<CcusagePeriods>;

    fn index(&self, section: CcusagePeriodsSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for CcusagePeriods {
    type ChildKey = CcusagePeriodsSection;
    type Child = SectionNode<CcusagePeriods>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = ClaudeUsageInput<'parent>;
    type Message = ClaudeIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = CcusagePeriodsSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<ClaudeUsageGroup> for CcusagePeriods {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, _input: ClaudeUsageInput<'_>, _clock: Clock) -> Presence {
        NodeValue::from(&self.periods).presence(|_periods| Presence::Listed)
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::CalendarDots(Weight::Regular).into()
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
                .shown_look(self.status_look(clock), clock),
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
            .shown_look(self.status_look(clock), clock);
        ControlledValue::Uncontrolled(NodeValue::from(&self.periods).view(config, |reading| {
            panel_figures(
                &config.theme.font,
                format!("{} today", spend_text(&reading.recent.today.usage.cost)),
            )
            .style(look.text_style())
            .into()
        }))
    }

    fn update(
        &mut self,
        message: ClaudeIndicatorMessage,
        input: ClaudeUsageInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ChildEvent<ClaudeIndicatorMessage>> {
        let ClaudeIndicatorMessage::CcusagePeriods(delivery) = message else {
            return NodeAction::None;
        };
        self.periods.receive(delivery, clock);
        let Some(reading) = self.periods.get() else {
            return NodeAction::None;
        };
        self.state.raised(
            NodeAlert::quota_pace(
                periods_severity(reading, clock),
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
        input: ClaudeUsageInput<'_>,
        liveness: Liveness,
        config: &Config,
    ) -> Subscription<ClaudeIndicatorMessage> {
        match liveness {
            Liveness::Closed => Subscription::none(),
            Liveness::Open | Liveness::Shown => source_subscription(ClaudeCcusagePeriodsSource {
                logs: claude_local_logs(config, input.credentials),
            })
            .map(ClaudeIndicatorMessage::CcusagePeriods),
        }
    }
}
