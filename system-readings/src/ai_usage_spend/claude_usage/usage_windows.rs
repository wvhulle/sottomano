use std::{path::PathBuf, time::Duration};

use chrono::{DateTime, TimeDelta, Utc};
use futures::Stream;
use rust_decimal::Decimal;
use rusty_money::iso;
use serde::Deserialize;
use uom::si::{f64::Ratio, ratio::percent};

use super::{
    Error, LoginKind, login_online_gate,
    oauth_usage_api::{self, PlanReply},
};
use crate::{
    PolledSource, ReadCadence, Source,
    ai_usage_spend::{
        spend_money::{Money, minor_units_money},
        subscription_plan::SubscriptionPlan,
        usage_quota::Quota,
    },
    source_loops::poll_loop,
    system_protocol_clients::{
        dbus_desktop_buses::SystemBus,
        http_json_client::{HttpJsonClient, deserialize_percent_ratio},
    },
};

const SESSION_LENGTH: TimeDelta = TimeDelta::hours(5);
const WEEKLY_LENGTH: TimeDelta = TimeDelta::days(7);

const CLAUDE_USAGE_WINDOWS_POLLING: Duration = Duration::from_mins(1);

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
    pub(crate) fn disabled_because(disabled_reason: &str) -> Self {
        ExtraStatus::DisabledBecause(disabled_reason.replace('_', " "))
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

#[derive(Debug, Clone, Hash)]
pub struct ClaudeUsageWindowsSource {
    pub system_bus: SystemBus,
    pub key_file: PathBuf,
}

impl Source for ClaudeUsageWindowsSource {
    type Value = ClaudeUsageWindows;
    type SourceError = Error;

    const NAME: &'static str = "Subscription windows";

    fn gate(&self) -> impl Stream<Item = Result<(), Self::SourceError>> + Send + 'static + use<> {
        login_online_gate(&self.system_bus, &self.key_file, LoginKind::Subscription)
    }

    fn read_values(
        self,
    ) -> impl Stream<Item = Result<Self::Value, Self::SourceError>> + Send + 'static {
        poll_loop(self)
    }

    fn read_cadence(_value: &Self::Value) -> ReadCadence {
        ReadCadence::Polled {
            period: Self::POLL_PERIOD,
        }
    }
}

impl PolledSource for ClaudeUsageWindowsSource {
    const POLL_PERIOD: Duration = CLAUDE_USAGE_WINDOWS_POLLING;

    type PollState = HttpJsonClient;

    async fn poll(
        &self,
        http_client: &mut HttpJsonClient,
    ) -> Result<ClaudeUsageWindows, Self::SourceError> {
        let http_client = http_client.clone();
        let key = self.key_file.clone();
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
                self.disabled_reason
                    .as_deref()
                    .map_or(ExtraStatus::Disabled, ExtraStatus::disabled_because)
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

impl From<&ClaudeUsageWindows> for ClaudeSessionWindow {
    fn from(windows: &ClaudeUsageWindows) -> Self {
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

impl From<&ClaudeUsageWindows> for ClaudeWeeklyWindow {
    fn from(windows: &ClaudeUsageWindows) -> Self {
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

impl From<&ClaudeUsageWindows> for ClaudeSonnetWindow {
    fn from(windows: &ClaudeUsageWindows) -> Self {
        ClaudeSonnetWindow {
            window: windows.sonnet.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClaudeExtraUsage {
    pub offer: ExtraUsageOffer,
}

impl From<&ClaudeUsageWindows> for ClaudeExtraUsage {
    fn from(windows: &ClaudeUsageWindows) -> Self {
        ClaudeExtraUsage {
            offer: windows.extra.clone(),
        }
    }
}
