use std::iter::once;

use chrono::{DateTime, Utc};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
};
use sottomano_system_readings::{
    SnapshotSource,
    ai_usage_spend::{
        claude_usage::{
            ClaudeUsageWindows, ExtraAllowance, ExtraSpend, ExtraUsageOffer, SonnetWindow,
            WindowUsage,
        },
        subscription_plan::SubscriptionPlan,
        usage_quota::{Pace, Quota},
    },
};
use sottomano_toml_config::Config;

use super::{ClaudeUsageBusRequest, ClaudeUsageGroup, ClaudeUsageInteraction, ClaudeUsageMessage};
use crate::{
    group_indicators::{
        indicator_alert::IndicatorAlert,
        indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutGauge},
        panel_node::{Held, Indicator, PanelNode, Refresh},
    },
    panel_menus::services_menu::{
        claude_usage_group::enterprise_spend::extra_status_rows, spend_to_level::level_from_used,
    },
};

pub fn claude_usage_windows_alert(windows: &ClaudeUsageWindows, clock: Clock) -> IndicatorAlert {
    let quota_windows = windows.quotas(clock.utc());
    let severity = Quota::worst_severity(&quota_windows)
        .unwrap_or_else(|| level_from_used(windows.fullest_window_used()));
    IndicatorAlert::of_severity(ClaudeUsageWindows::NAME, severity)
        .with_quota_windows(quota_windows)
}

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

pub struct ClaudeUsageWindowsNode<'model> {
    pub group: &'model ClaudeUsageGroup,
}

impl<'model> PanelNode<'model> for ClaudeUsageWindowsNode<'model> {
    type Message = ClaudeUsageMessage;
    type Interaction = ClaudeUsageInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed(ClaudeUsageWindows::NAME)
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::Gauge(Weight::Regular).into())
    }

    fn children(&self, _config: &'model Config, clock: Clock) -> Vec<Section> {
        self.group
            .usage_windows
            .sections_described_by(|snapshot| claude_usage_windows_hover_card(snapshot, clock))
    }
}

impl<'model> Indicator<'model> for ClaudeUsageWindowsNode<'model> {
    type Reading = ClaudeUsageWindows;

    fn reading(&self) -> Held<'model, ClaudeUsageWindows> {
        Held::from(&self.group.usage_windows)
    }

    fn readout(
        &self,
        windows: &'model ClaudeUsageWindows,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        let fullest_used = windows.fullest_window_used();
        IndicatorReadout {
            gauge: ReadoutGauge::Gauged {
                fill: fullest_used,
                live: fullest_used,
            },
            ..IndicatorReadout::default()
        }
    }

    fn alert(
        &self,
        windows: &'model ClaudeUsageWindows,
        _config: &'model Config,
        clock: Clock,
    ) -> IndicatorAlert {
        claude_usage_windows_alert(windows, clock)
    }

    fn refresh(&self, _config: &Config) -> Refresh<ClaudeUsageMessage, ClaudeUsageInteraction> {
        Refresh::Interaction(ClaudeUsageInteraction::OnBuses(
            ClaudeUsageBusRequest::RefreshUsageWindows,
        ))
    }
}
