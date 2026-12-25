use std::iter::once;

use chrono::{DateTime, Utc};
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
        hover_card_body::{
            Caption, Section, SectionBody, SectionContent, dictionary_table,
            shown_hover_card::HoverCard,
        },
        latest_source_value::LatestSourceValue,
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
    shell_theme::{
        alert_recovery::ShownLook, engaged_looks::status_glyph, menu_row_metrics::menu_metrics,
        status_look::StatusLook,
    },
};
use sottomano_system_readings::{
    Source,
    ai_usage_spend::{
        claude_usage::{
            ClaudeExtraUsage, ClaudeSessionWindow, ClaudeSonnetWindow, ClaudeUsageWindows,
            ClaudeUsageWindowsSource, ClaudeWeeklyWindow, ExtraAllowance, ExtraSpend, ExtraUsage,
            ExtraUsageOffer, SonnetWindow, WindowUsage,
        },
        subscription_plan::SubscriptionPlan,
        usage_quota::{Pace, Quota},
    },
    system_protocol_clients::dbus_desktop_buses::SystemBus,
};
use sottomano_toml_config::{
    Config,
    percentage::Percentage,
    secrets::StoredSecret,
    severity::{Severity, SeverityLimits},
};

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

fn window_sections(
    windows: &LatestSourceValue<ClaudeUsageWindowsSource>,
    clock: Clock,
) -> [Section; 5] {
    let now = clock.utc();
    [
        windows.section(plan_section),
        windows.titled_section("Session window", |windows_value| {
            let session = &ClaudeSessionWindow::from(windows_value);
            window_section(
                &session.window,
                session.quota(now).as_ref().and_then(Quota::pace),
                now,
            )
        }),
        windows.titled_section("Weekly window", |windows_value| {
            let weekly = &ClaudeWeeklyWindow::from(windows_value);
            window_section(
                &weekly.window,
                weekly.quota(now).as_ref().and_then(Quota::pace),
                now,
            )
        }),
        windows.titled_section("Weekly Sonnet window", |windows_value| {
            let sonnet = &ClaudeSonnetWindow::from(windows_value);
            match &sonnet.window {
                SonnetWindow::Tracked(window) => window_section(
                    window,
                    sonnet.quota(now).as_ref().and_then(Quota::pace),
                    now,
                ),
                SonnetWindow::Untracked => SectionBody {
                    caption: Caption::Uncaptioned,
                    content: SectionContent::Paragraph("no separate Sonnet limit".into()),
                },
            }
        }),
        windows.titled_section("Extra usage", |windows_value| {
            let extra = &ClaudeExtraUsage::from(windows_value);
            match &extra.offer {
                ExtraUsageOffer::Taken(extra) => extra_section(extra),
                ExtraUsageOffer::NeverUsed => SectionBody {
                    caption: Caption::Uncaptioned,
                    content: SectionContent::Paragraph("extra usage never used".into()),
                },
            }
        }),
    ]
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

pub struct UsageWindowsRow {
    pub windows: LatestSourceValue<ClaudeUsageWindowsSource>,
    pub credentials: StoredSecret,
    pub state: ToastingState,
    pub system_bus: BusLink<SystemBus>,
}

#[derive(Debug, Clone)]
pub enum UsageWindowsMessage {
    Windows(Box<Result<ClaudeUsageWindows, <ClaudeUsageWindowsSource as Source>::SourceError>>),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for UsageWindowsMessage {
    fn from(message: NodeStateMessage) -> Self {
        UsageWindowsMessage::State(message)
    }
}

impl UsageWindowsRow {
    fn status_look(&self, config: &Config, clock: Clock) -> StatusLook {
        StatusLook {
            severity: self.windows.get().map_or(Severity::Normal, |reading| {
                usage_windows_severity(reading, config.panel_menus.services.budget_used, clock)
            }),
            ..StatusLook::default()
        }
    }

    #[must_use]
    pub fn presence(&self) -> Presence {
        NodeValue::from(&self.windows).presence(|_windows| Presence::Listed)
    }

    fn value_view<'node>(
        &'node self,
        config: &'node Config,
        look: ShownLook,
    ) -> Element<'node, UsageWindowsMessage> {
        NodeValue::from(&self.windows).view(config, |windows| {
            Gauge::new(
                windows.fullest_window_used(),
                look,
                config.theme.font.icon_size_px,
                config.theme.line_widths.fill_gauges,
            )
            .into()
        })
    }
}

impl PanelNode for UsageWindowsRow {
    type Message = UsageWindowsMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, UsageWindowsMessage> {
        fn icon_view<'node>(
            config: &Config,
            look: ShownLook,
        ) -> Element<'node, UsageWindowsMessage> {
            status_glyph(
                Phosphor::Gauge(Weight::Regular).into(),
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
        message: UsageWindowsMessage,
        config: &Config,
        clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<UsageWindowsMessage> {
        match message {
            UsageWindowsMessage::Windows(delivery) => {
                self.windows.receive(*delivery, clock);
                let Some(windows) = self.windows.get() else {
                    return NodeAction::None;
                };
                let alert = NodeAlert::quota_pace(
                    usage_windows_severity(windows, config.panel_menus.services.budget_used, clock),
                    windows.quotas(clock.utc()),
                );
                self.state
                    .raised(&alert, &self.name(), config, clock, parent_state)
            }
            UsageWindowsMessage::State(message) => {
                self.system_bus.adopt(&message);
                self.state.update(message, parent_state)
            }
        }
    }

    fn subscription(
        &self,
        _config: &Config,
        parent_state: Self::ParentState<'_>,
    ) -> Subscription<UsageWindowsMessage> {
        let StoredSecret::Present(credentials) = &self.credentials else {
            return Subscription::none();
        };
        match self.state.liveness(parent_state) {
            Liveness::Closed => Subscription::none(),
            Liveness::Open | Liveness::Shown => self
                .system_bus
                .subscription(|bus| {
                    source_subscription(ClaudeUsageWindowsSource {
                        system_bus: bus,
                        key_file: credentials.clone(),
                    })
                })
                .map(|delivery| UsageWindowsMessage::Windows(Box::new(delivery))),
        }
    }
}

impl CardedNode for UsageWindowsRow {
    fn name(&self) -> NodeName {
        NodeName::fixed(ClaudeUsageWindowsSource::NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let sections = { window_sections(&self.windows, clock) };
        self.gestures(config, from_parent).hover_card(sections)
    }
}
