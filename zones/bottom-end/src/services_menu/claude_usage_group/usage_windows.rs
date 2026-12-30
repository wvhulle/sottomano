use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    iter::once,
    ops::Index,
};

use chrono::{DateTime, Utc};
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
        hover_card_body::{Caption, SectionBody, SectionContent, dictionary_table, headed_table},
        keyed_record_table::{ColumnHeading, TableRecord},
        latest_source_value::LatestSourceValue,
        value_cells::{LabeledValue, ValueCell},
    },
    localized_text::localized_quantities::Quantity,
    shell_theme::{engaged_looks::status_glyph, status_look::StatusLook},
};
use sottomano_system_readings::{
    Source,
    ai_usage_spend::{
        claude_usage::{
            ClaudeExtraUsage, ClaudeSessionWindow, ClaudeUsageWindows, ClaudeUsageWindowsSource,
            ClaudeWeeklyWindow, ExtraAllowance, ExtraSpend, ExtraUsage, ExtraUsageOffer,
            WeeklyModelWindow, WindowUsage,
        },
        subscription_plan::SubscriptionPlan,
        usage_quota::{Pace, Quota},
    },
};
use sottomano_toml_config::{
    Config,
    percentage::Percentage,
    secrets::StoredSecret,
    severity::{Severity, SeverityLimits},
};

use super::{ClaudeIndicatorMessage, ClaudeUsageGroup, ClaudeUsageInput};
use crate::services_menu::{
    claude_usage_group::enterprise_spend::extra_status_rows, spend_to_level::level_from_used,
};

fn usage_windows_severity(
    windows: &ClaudeUsageWindows,
    budget_used: SeverityLimits<Percentage>,
    clock: Clock,
) -> Severity {
    Quota::worst_severity(&windows.quotas(clock.utc()))
        .unwrap_or_else(|| level_from_used(windows.fullest_window_used(), budget_used))
}

fn plan_section(windows: &ClaudeUsageWindows) -> SectionBody {
    match &windows.plan {
        SubscriptionPlan::Named(plan) => {
            SectionBody::from(dictionary_table([LabeledValue::new("Plan", plan.as_str())]))
        }
        SubscriptionPlan::Unnamed => SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Paragraph("no plan name reported".into()),
        },
    }
}

fn window_section(
    window: &WindowUsage,
    paces: impl IntoIterator<Item = Pace>,
    now: DateTime<Utc>,
) -> SectionBody {
    let used = LabeledValue::new("Used", Quantity::share(window.utilization).decimals(2));
    let pace_entries = paces.into_iter().map(|pace| match pace {
        Pace::Lasts { at_reset } => {
            LabeledValue::new("Projected At Reset", Quantity::share(at_reset).decimals(2))
        }
        Pace::RunsOut { at } => LabeledValue::new("Runs Out In", ValueCell::duration(at - now)),
        Pace::Exceeded => LabeledValue::new("Used Up", "already"),
    });
    let resets = window
        .resets_at
        .map(|at| LabeledValue::new("Resets In", ValueCell::duration(at - now)));
    SectionBody::from(dictionary_table(
        once(used).chain(pace_entries).chain(resets),
    ))
}

fn weekly_models_section(weekly_models: &[WeeklyModelWindow], now: DateTime<Utc>) -> SectionBody {
    SectionBody::from(headed_table(
        [
            ColumnHeading::titled("Used"),
            ColumnHeading::titled("Projected At Reset"),
            ColumnHeading::titled("Resets In"),
        ],
        weekly_models.iter().map(|weekly_model| {
            let projected_at_reset = weekly_model
                .quota(now)
                .as_ref()
                .and_then(Quota::projected_at_reset);
            TableRecord::with_cells(
                weekly_model.model_name.as_str(),
                [
                    Quantity::share(weekly_model.window.utilization)
                        .decimals(2)
                        .into(),
                    projected_at_reset.map_or(ValueCell::Blank, |at_reset| {
                        Quantity::share(at_reset).decimals(2).into()
                    }),
                    weekly_model
                        .window
                        .resets_at
                        .map_or(ValueCell::Blank, |at| ValueCell::duration(at - now)),
                ],
            )
        }),
    ))
}

fn extra_section(extra: &ExtraUsage) -> SectionBody {
    let mut extra_rows = extra_status_rows(&extra.status);
    if let ExtraSpend::Spent(spent) = extra.spent {
        extra_rows.push(LabeledValue::new(
            "Spent This Month",
            Quantity::spend(spent),
        ));
    }
    if let ExtraAllowance::Capped {
        monthly_limit,
        used_share,
    } = extra.allowance
    {
        extra_rows.push(LabeledValue::new(
            "Monthly Limit",
            Quantity::spend(monthly_limit),
        ));
        extra_rows.push(LabeledValue::new(
            "Used",
            Quantity::share(used_share).decimals(2),
        ));
    }
    SectionBody::from(dictionary_table(extra_rows))
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum UsageWindowsSection {
    Plan,
    SessionWindow,
    WeeklyWindow,
    WeeklyModelWindows,
    ExtraUsage,
}

pub struct UsageWindows {
    pub state: ChildState,
    pub windows: LatestSourceValue<ClaudeUsageWindowsSource>,
    pub sections: BTreeMap<UsageWindowsSection, SectionNode<UsageWindows>>,
}

impl From<&StoredSecret> for UsageWindows {
    fn from(stored_secret: &StoredSecret) -> Self {
        Self {
            state: ChildState::default(),
            windows: LatestSourceValue::keyed_by_secret(stored_secret),
            sections: BTreeMap::from([
                (
                    UsageWindowsSection::Plan,
                    SectionNode::<UsageWindows>::listed(
                        ClaudeUsageWindowsSource::NAME,
                        |node, _input, _config, _clock| node.windows.section(plan_section),
                    ),
                ),
                (
                    UsageWindowsSection::SessionWindow,
                    SectionNode::<UsageWindows>::listed(
                        "Session window",
                        |node, _input, _config, clock| {
                            node.windows.section(|windows| {
                                let now = clock.utc();
                                let session = ClaudeSessionWindow::from(windows);
                                window_section(
                                    &session.window,
                                    session.quota(now).as_ref().and_then(Quota::pace),
                                    now,
                                )
                            })
                        },
                    ),
                ),
                (
                    UsageWindowsSection::WeeklyWindow,
                    SectionNode::<UsageWindows>::listed(
                        "Weekly window",
                        |node, _input, _config, clock| {
                            node.windows.section(|windows| {
                                let now = clock.utc();
                                let weekly = ClaudeWeeklyWindow::from(windows);
                                window_section(
                                    &weekly.window,
                                    weekly.quota(now).as_ref().and_then(Quota::pace),
                                    now,
                                )
                            })
                        },
                    ),
                ),
                (
                    UsageWindowsSection::WeeklyModelWindows,
                    SectionNode::<UsageWindows> {
                        title: "Weekly model windows",
                        presence: |node, _input| match node.windows.get() {
                            Some(windows) if !windows.weekly_models.is_empty() => Presence::Listed,
                            Some(_) | None => Presence::Unlisted,
                        },
                        draw: |node, _input, _config, clock| {
                            node.windows.section(|windows| {
                                weekly_models_section(&windows.weekly_models, clock.utc())
                            })
                        },
                    },
                ),
                (
                    UsageWindowsSection::ExtraUsage,
                    SectionNode::<UsageWindows>::listed(
                        "Extra usage",
                        |node, _input, _config, _clock| {
                            node.windows.section(|windows| {
                                match &ClaudeExtraUsage::from(windows).offer {
                                    ExtraUsageOffer::Taken(extra) => extra_section(extra),
                                    ExtraUsageOffer::NeverUsed => SectionBody {
                                        caption: Caption::Uncaptioned,
                                        content: SectionContent::Paragraph(
                                            "extra usage never used".into(),
                                        ),
                                    },
                                }
                            })
                        },
                    ),
                ),
            ]),
        }
    }
}

impl UsageWindows {
    fn status_look(&self, config: &Config, clock: Clock) -> StatusLook {
        StatusLook {
            severity: self.windows.get().map_or(Severity::Normal, |windows| {
                usage_windows_severity(windows, config.panel_menus.services.budget_used, clock)
            }),
            ..StatusLook::default()
        }
    }
}

impl Display for UsageWindows {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(ClaudeUsageWindowsSource::NAME)
    }
}

impl Index<UsageWindowsSection> for UsageWindows {
    type Output = SectionNode<UsageWindows>;

    fn index(&self, section: UsageWindowsSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for UsageWindows {
    type ChildKey = UsageWindowsSection;
    type Child = SectionNode<UsageWindows>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = ClaudeUsageInput<'parent>;
    type Message = ClaudeIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = UsageWindowsSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<ClaudeUsageGroup> for UsageWindows {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, _input: ClaudeUsageInput<'_>, _clock: Clock) -> Presence {
        NodeValue::from(&self.windows).presence(|_windows| Presence::Listed)
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::Gauge(Weight::Regular).into()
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
        ControlledValue::Uncontrolled(NodeValue::from(&self.windows).view(config, |windows| {
            Gauge::new(
                windows.fullest_window_used(),
                look,
                config.theme.font.icon_size_px,
                config.theme.line_widths.fill_gauges,
            )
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
        let ClaudeIndicatorMessage::UsageWindows(delivery) = message else {
            return NodeAction::None;
        };
        self.windows.receive(*delivery, clock);
        let Some(reading) = self.windows.get() else {
            return NodeAction::None;
        };
        self.state.raised(
            NodeAlert::quota_pace(
                usage_windows_severity(reading, config.panel_menus.services.budget_used, clock),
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
        _config: &Config,
    ) -> Subscription<ClaudeIndicatorMessage> {
        let StoredSecret::Present(credentials) = input.credentials else {
            return Subscription::none();
        };
        match liveness {
            Liveness::Closed => Subscription::none(),
            Liveness::Open | Liveness::Shown => input
                .system_bus
                .subscription(|system_bus| {
                    source_subscription(ClaudeUsageWindowsSource {
                        system_bus,
                        key_file: credentials.clone(),
                    })
                })
                .map(|delivery| ClaudeIndicatorMessage::UsageWindows(Box::new(delivery))),
        }
    }
}
