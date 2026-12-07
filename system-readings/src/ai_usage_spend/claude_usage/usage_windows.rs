use std::{path::PathBuf, time::Duration};

use chrono::{DateTime, TimeDelta, Utc};
use futures::Stream;
use rust_decimal::Decimal;
use rusty_money::iso;
use serde::Deserialize;
use uom::si::{f64::Ratio, ratio::percent};

use super::{
    Error, LoginKind, login_polls,
    oauth_usage_api::{self, PlanReply},
};
use crate::{
    DerivedSource, SnapshotFetch, SnapshotSource,
    ai_usage_spend::{
        spend_money::{Money, minor_units_money},
        subscription_plan::SubscriptionPlan,
        usage_quota::Quota,
    },
    delivery_cadence_drivers::{DeliveryCadence, PeriodicPolling},
    system_protocol_clients::{
        dbus_desktop_buses::{OnBus, SystemBus},
        http_json_client::{HttpJsonClient, deserialize_percent_ratio},
    },
};

const SESSION_LENGTH: TimeDelta = TimeDelta::hours(5);
const WEEKLY_LENGTH: TimeDelta = TimeDelta::days(7);

const CLAUDE_USAGE_WINDOWS_POLLING: PeriodicPolling =
    PeriodicPolling::every(Duration::from_mins(1));

#[derive(Deserialize)]
struct Usage {
    five_hour: WindowUsage,
    seven_day: WindowUsage,
    seven_day_sonnet: Option<WindowUsage>,
    #[serde(rename = "extra_usage")]
    overage: Option<Overage>,
}

#[derive(Deserialize)]
struct Overage {
    #[serde(default)]
    is_enabled: bool,
    used_credits: Option<Decimal>,
    monthly_limit: Option<Decimal>,
    utilization: Option<f64>,
    #[serde(default)]
    currency: String,
    decimal_places: Option<u8>,
    disabled_reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct WindowUsage {
    #[serde(deserialize_with = "deserialize_percent_ratio")]
    pub utilization: Ratio,
    pub resets_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ExtraStatus {
    Enabled,
    Disabled,
    DisabledBecause(String),
}

impl ExtraStatus {
    pub(crate) fn disabled(disabled_reason: Option<&str>) -> Self {
        disabled_reason.map_or(ExtraStatus::Disabled, |reason| {
            ExtraStatus::DisabledBecause(reason.replace('_', " "))
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ExtraSpend {
    Spent(Money),
    Unreported,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ExtraAllowance {
    Capped {
        monthly_limit: Money,
        used_share: Ratio,
    },
    NoCapReported,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExtraUsage {
    pub status: ExtraStatus,
    pub spent: ExtraSpend,
    pub allowance: ExtraAllowance,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SonnetWindow {
    Tracked(WindowUsage),
    Untracked,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ExtraUsageOffer {
    Taken(ExtraUsage),
    NeverUsed,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClaudeUsageWindows {
    pub plan: SubscriptionPlan,
    pub session: WindowUsage,
    pub weekly: WindowUsage,
    pub sonnet: SonnetWindow,
    pub extra: ExtraUsageOffer,
}

impl ClaudeUsageWindows {
    #[must_use]
    pub fn fullest_window_used(&self) -> Ratio {
        self.all_usage_windows()
            .map(|window| window.utilization)
            .fold(Ratio::new::<percent>(0.0), Ratio::max)
    }

    #[must_use]
    pub fn session_quota(&self, now: DateTime<Utc>) -> Option<Quota> {
        self.session.quota("Claude session", SESSION_LENGTH, now)
    }

    #[must_use]
    pub fn weekly_quota(&self, now: DateTime<Utc>) -> Option<Quota> {
        self.weekly.quota("Claude weekly limit", WEEKLY_LENGTH, now)
    }

    fn all_usage_windows(&self) -> impl Iterator<Item = &WindowUsage> {
        let sonnet = match &self.sonnet {
            SonnetWindow::Tracked(sonnet) => Some(sonnet),
            SonnetWindow::Untracked => None,
        };
        [&self.session, &self.weekly].into_iter().chain(sonnet)
    }

    #[must_use]
    pub fn sonnet_quota(&self, now: DateTime<Utc>) -> Option<Quota> {
        let SonnetWindow::Tracked(sonnet) = &self.sonnet else {
            return None;
        };
        sonnet.quota("Claude weekly Sonnet limit", WEEKLY_LENGTH, now)
    }
}

impl WindowUsage {
    fn quota(&self, label: &'static str, length: TimeDelta, now: DateTime<Utc>) -> Option<Quota> {
        Some(Quota::within_window(
            label,
            self.utilization,
            self.resets_at?,
            length,
            now,
        ))
    }
}

impl ClaudeUsageWindows {
    #[must_use]
    pub fn quotas(&self, now: DateTime<Utc>) -> Vec<Quota> {
        let extra = self.extra_quota(now);
        [
            self.session_quota(now),
            self.weekly_quota(now),
            self.sonnet_quota(now),
            extra,
        ]
        .into_iter()
        .flatten()
        .collect()
    }
}

impl ClaudeUsageWindows {
    fn extra_quota(&self, now: DateTime<Utc>) -> Option<Quota> {
        let ExtraUsageOffer::Taken(ExtraUsage {
            status: ExtraStatus::Enabled,
            allowance: ExtraAllowance::Capped { used_share, .. },
            ..
        }) = &self.extra
        else {
            return None;
        };
        let window_used_up = self
            .all_usage_windows()
            .any(|window| window.utilization >= Ratio::new::<percent>(100.0));
        if !window_used_up {
            return None;
        }
        Quota::within_calendar_month("Claude extra usage", *used_share, now)
    }
}

impl SnapshotSource for ClaudeUsageWindows {
    type Error = Error;
    type StreamInputs = OnBus<SystemBus, PathBuf>;

    const NAME: &'static str = "Subscription windows";

    fn snapshot_stream(
        inputs: Self::StreamInputs,
    ) -> impl Stream<Item = SnapshotFetch<Self>> + Send {
        login_polls(
            CLAUDE_USAGE_WINDOWS_POLLING,
            inputs,
            LoginKind::Subscription,
            Self::poll,
        )
    }

    fn delivery_cadence(&self) -> DeliveryCadence {
        DeliveryCadence::PeriodicPolling(CLAUDE_USAGE_WINDOWS_POLLING)
    }
}

impl ClaudeUsageWindows {
    async fn poll(http_client: HttpJsonClient, key: PathBuf) -> Result<Self, Error> {
        let PlanReply { plan, reply: usage } =
            oauth_usage_api::fetch::<Usage>(&http_client, &key, oauth_usage_api::USAGE_URL).await?;
        Ok(ClaudeUsageWindows {
            plan,
            extra: usage
                .overage
                .as_ref()
                .map_or(ExtraUsageOffer::NeverUsed, Overage::extra_usage),
            session: usage.five_hour,
            weekly: usage.seven_day,
            sonnet: usage
                .seven_day_sonnet
                .map_or(SonnetWindow::Untracked, SonnetWindow::Tracked),
        })
    }
}

impl Overage {
    fn extra_usage(&self) -> ExtraUsageOffer {
        let ever_used = self
            .used_credits
            .is_some_and(|credits| credits > Decimal::ZERO);
        if !self.is_enabled && !ever_used {
            return ExtraUsageOffer::NeverUsed;
        }
        ExtraUsageOffer::Taken(ExtraUsage {
            status: if self.is_enabled {
                ExtraStatus::Enabled
            } else {
                ExtraStatus::disabled(self.disabled_reason.as_deref())
            },
            spent: self
                .used_credits
                .and_then(|minor| self.money(minor))
                .map_or(ExtraSpend::Unreported, ExtraSpend::Spent),
            allowance: self.allowance(),
        })
    }

    fn allowance(&self) -> ExtraAllowance {
        let Some(monthly_limit) = self.monthly_limit.and_then(|minor| self.money(minor)) else {
            return ExtraAllowance::NoCapReported;
        };
        let Some(utilization) = self.utilization else {
            return ExtraAllowance::NoCapReported;
        };
        ExtraAllowance::Capped {
            monthly_limit,
            used_share: Ratio::new::<percent>(utilization),
        }
    }

    fn money(&self, minor_units: Decimal) -> Option<Money> {
        let currency = iso::find(&self.currency)?;
        let exponent = self.decimal_places.map_or(currency.exponent, u32::from);
        Some(minor_units_money(minor_units, currency, exponent))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClaudeSessionWindow {
    pub window: WindowUsage,
}

impl ClaudeSessionWindow {
    #[must_use]
    pub fn quota(&self, now: DateTime<Utc>) -> Option<Quota> {
        self.window.quota("Claude session", SESSION_LENGTH, now)
    }
}

impl DerivedSource for ClaudeSessionWindow {
    type Base = ClaudeUsageWindows;

    const NAME: &'static str = "Session window";

    fn derive(windows: &ClaudeUsageWindows) -> Self {
        ClaudeSessionWindow {
            window: windows.session.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClaudeWeeklyWindow {
    pub window: WindowUsage,
}

impl ClaudeWeeklyWindow {
    #[must_use]
    pub fn quota(&self, now: DateTime<Utc>) -> Option<Quota> {
        self.window.quota("Claude weekly limit", WEEKLY_LENGTH, now)
    }
}

impl DerivedSource for ClaudeWeeklyWindow {
    type Base = ClaudeUsageWindows;

    const NAME: &'static str = "Weekly window";

    fn derive(windows: &ClaudeUsageWindows) -> Self {
        ClaudeWeeklyWindow {
            window: windows.weekly.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClaudeSonnetWindow {
    pub window: SonnetWindow,
}

impl ClaudeSonnetWindow {
    #[must_use]
    pub fn quota(&self, now: DateTime<Utc>) -> Option<Quota> {
        let SonnetWindow::Tracked(sonnet) = &self.window else {
            return None;
        };
        sonnet.quota("Claude weekly Sonnet limit", WEEKLY_LENGTH, now)
    }
}

impl DerivedSource for ClaudeSonnetWindow {
    type Base = ClaudeUsageWindows;

    const NAME: &'static str = "Weekly Sonnet window";

    fn derive(windows: &ClaudeUsageWindows) -> Self {
        ClaudeSonnetWindow {
            window: windows.sonnet.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClaudeExtraUsage {
    pub offer: ExtraUsageOffer,
}

impl DerivedSource for ClaudeExtraUsage {
    type Base = ClaudeUsageWindows;

    const NAME: &'static str = "Extra usage";

    fn derive(windows: &ClaudeUsageWindows) -> Self {
        ClaudeExtraUsage {
            offer: windows.extra.clone(),
        }
    }
}
