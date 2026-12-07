use std::{iter::once, path::PathBuf};

use chrono::{DateTime, Utc};
use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{Element, Subscription};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
    shell_theme::{
        engaged_looks::status_glyph, menu_row_metrics::menu_metrics, status_look::StatusLook,
    },
};
use sottomano_system_readings::{
    SnapshotFetch, SnapshotSource,
    ai_usage_spend::{
        claude_usage::{
            ClaudeUsageWindows, ExtraAllowance, ExtraSpend, ExtraUsageOffer, SonnetWindow,
            WindowUsage,
        },
        subscription_plan::SubscriptionPlan,
        usage_quota::{Pace, Quota},
    },
    system_protocol_clients::dbus_desktop_buses::{OnBus, SystemBus},
};
use sottomano_toml_config::{Config, secrets::StoredSecret, severity::Severity};

use crate::{
    bottom_end_zone::services_menu::{
        claude_usage_group::enterprise_spend::extra_status_rows, snapshot_presence,
        spend_to_level::level_from_used,
    },
    group_indicators::{
        gauge::Gauge,
        indicator_alert::NodeAlert,
        node_tree::{
            BusLink, HoverCarded, IndicatorState, Liveness, NodeAction, NodeCard, NodePlace,
            NodeStateMessage, NodeValue, PanelItem, PanelNode, Presence,
        },
        subscribed_snapshot::SubscribedSnapshot,
    },
};

fn usage_windows_severity(windows: &ClaudeUsageWindows, clock: Clock) -> Severity {
    Quota::worst_severity(&windows.quotas(clock.utc()))
        .unwrap_or_else(|| level_from_used(windows.fullest_window_used()))
}

#[must_use]
pub fn claude_usage_windows_hover_card(windows: &ClaudeUsageWindows, clock: Clock) -> Vec<Section> {
    let now = clock.utc();
    let mut subscription_rows = Vec::new();
    if let SubscriptionPlan::Named(plan) = &windows.plan {
        subscription_rows.push(LabeledValue::new("Plan", plan.as_str()));
    }
    let mut sections = vec![
        Section::new("Subscription", dictionary_table(subscription_rows)),
        window_section(
            "Session",
            &windows.session,
            windows.session_quota(now).as_ref(),
            now,
        ),
        window_section(
            "Weekly",
            &windows.weekly,
            windows.weekly_quota(now).as_ref(),
            now,
        ),
    ];
    if let SonnetWindow::Tracked(sonnet) = &windows.sonnet {
        sections.push(window_section(
            "Weekly Sonnet",
            sonnet,
            windows.sonnet_quota(now).as_ref(),
            now,
        ));
    }
    sections.push(extra_section(&windows.extra));
    sections
}

fn window_section(
    title: &str,
    window: &WindowUsage,
    quota: Option<&Quota>,
    now: DateTime<Utc>,
) -> Section {
    let used = LabeledValue::new("Used", Quantity::share(window.utilization).decimals(2));
    let pace_entry = quota.and_then(Quota::pace).map(|pace| match pace {
        Pace::Lasts { at_reset } => {
            LabeledValue::new("Projected At Reset", Quantity::share(at_reset).decimals(2))
        }
        Pace::RunsOut { at } => LabeledValue::new("Runs Out In", ValueCell::duration(at - now)),
        Pace::Exceeded => LabeledValue::new("Used Up", "already"),
    });
    let resets = window
        .resets_at
        .map(|at| LabeledValue::new("Resets In", ValueCell::duration(at - now)));
    Section::new(
        title,
        dictionary_table(once(used).chain(pace_entry).chain(resets)),
    )
}

fn extra_section(extra: &ExtraUsageOffer) -> Section {
    let ExtraUsageOffer::Taken(extra) = extra else {
        return Section::new("Extra Usage", dictionary_table([]));
    };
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
    Section::new("Extra Usage", dictionary_table(extra_rows))
}

pub struct UsageWindowsRow {
    pub windows: SubscribedSnapshot<ClaudeUsageWindows>,
    pub credentials: StoredSecret,
    pub state: IndicatorState,
    pub system_bus: BusLink<SystemBus>,
}

#[derive(Debug, Clone)]
pub enum UsageWindowsMessage {
    Windows(Box<SnapshotFetch<ClaudeUsageWindows>>),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for UsageWindowsMessage {
    fn from(message: NodeStateMessage) -> Self {
        UsageWindowsMessage::State(message)
    }
}

impl UsageWindowsRow {
    fn status_look(&self, clock: Clock) -> StatusLook {
        StatusLook {
            severity: self.windows.get().map_or(Severity::Normal, |reading| {
                usage_windows_severity(reading, clock)
            }),
            ..StatusLook::default()
        }
    }

    #[must_use]
    pub fn presence(&self) -> Presence {
        snapshot_presence(&self.windows, |_windows| Presence::Listed)
    }

    fn value_view<'node>(
        &'node self,
        config: &'node Config,
        look: StatusLook,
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
    type Input<'input> = NodePlace;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: NodePlace,
    ) -> Element<'node, UsageWindowsMessage> {
        fn icon_view<'node>(
            config: &Config,
            look: StatusLook,
        ) -> Element<'node, UsageWindowsMessage> {
            status_glyph(
                Phosphor::Gauge(Weight::Regular).into(),
                look,
                config.theme.font.icon_size_px,
            )
        }

        let look = self.status_look(clock);
        match place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config, look))
                    .value(self.value_view(config, look))
                    .toggles(self.state.toggles(config)),
            )
            .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => PanelItem::new(icon_view(config, look))
                .value(self.value_view(config, look))
                .view(&self.state, config),
            NodePlace::Handle(_) => self.value_view(config, look),
        }
    }

    fn update(
        &mut self,
        message: UsageWindowsMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<UsageWindowsMessage> {
        match message {
            UsageWindowsMessage::Windows(delivery) => {
                self.windows.receive(*delivery, clock);
                let Some(windows) = self.windows.get() else {
                    return NodeAction::None;
                };
                let alert = NodeAlert::from(usage_windows_severity(windows, clock))
                    .with_quota_windows(windows.quotas(clock.utc()));
                self.state.raised(alert, &self.name(), config, clock)
            }
            UsageWindowsMessage::State(message) => {
                self.system_bus.adopt(&message);
                self.state.update(message)
            }
        }
    }

    fn subscription(&self, _config: &Config) -> Subscription<UsageWindowsMessage> {
        let StoredSecret::Present(credentials) = &self.credentials else {
            return Subscription::none();
        };
        match self.state.liveness() {
            Liveness::Closed => Subscription::none(),
            Liveness::Open | Liveness::Pinned | Liveness::Watched => self
                .system_bus
                .keyed_snapshot_subscription::<ClaudeUsageWindows, PathBuf>(
                    credentials.clone(),
                    |bus, inputs| OnBus { bus, inputs },
                )
                .map(|(_credentials, delivery)| UsageWindowsMessage::Windows(Box::new(delivery))),
        }
    }
}

impl HoverCarded for UsageWindowsRow {
    type CardInput<'input> = NodePlace;

    fn name(&self) -> NodeName {
        NodeName::fixed(ClaudeUsageWindows::NAME)
    }

    fn card<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        input: Self::CardInput<'node>,
    ) -> NodeCard {
        let sections = {
            self.windows
                .sections_described_by(|windows| claude_usage_windows_hover_card(windows, clock))
        };
        NodeCard::described(sections, &self.gestures(config, input))
    }
}
