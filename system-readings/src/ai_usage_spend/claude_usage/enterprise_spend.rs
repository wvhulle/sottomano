use std::{path::PathBuf, time::Duration};

use chrono::{DateTime, Local, Utc};
use futures::Stream;
use rust_decimal::Decimal;
use rusty_money::iso;
use serde::Deserialize;
use uom::si::{f64::Ratio, ratio::percent};

use super::{
    Error, ExtraStatus, LoginKind, login_online_gate,
    oauth_api_requests::{self, PlanReply},
    title_case,
};
use crate::{
    PolledSource, ReadCadence, Source,
    ai_usage_spend::{
        calendar_spend_forecast::CalendarSpan,
        spend_money::{Money, minor_units_money},
        usage_quota::Quota,
    },
    source_loops::poll_loop,
    system_protocol_clients::{dbus_desktop_buses::SystemBus, http_json_client::HttpJsonClient},
};

const CLAUDE_ENTERPRISE_POLLING: Duration = Duration::from_mins(5);

#[derive(Deserialize)]
struct Usage {
    spend: Spend,
}

#[derive(Deserialize)]
struct Spend {
    used: MinorAmount,
    limit: Option<MinorAmount>,
    percent: f64,
    enabled: bool,
    disabled_reason: Option<String>,
}

#[derive(Deserialize)]
struct MinorAmount {
    amount_minor: Decimal,
    currency: String,
    exponent: u8,
}

#[derive(Deserialize)]
struct Profile {
    organization: Organization,
}

#[derive(Deserialize)]
struct Organization {
    name: String,
    seat_tier: String,
    subscription_status: String,
}

impl TryFrom<MinorAmount> for Money {
    type Error = Error;

    fn try_from(amount: MinorAmount) -> Result<Self, Self::Error> {
        let Some(currency) = iso::find(&amount.currency) else {
            return Err(Error::UnknownCurrency(amount.currency));
        };
        Ok(minor_units_money(
            amount.amount_minor,
            currency,
            u32::from(amount.exponent),
        ))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SpendLimit {
    Capped(Money),
    Uncapped,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClaudeEnterpriseSpend {
    pub status: ExtraStatus,
    pub used: Money,
    pub limit: SpendLimit,
    pub used_share: Ratio,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClaudeOrganization {
    pub organization: String,
    pub seat_tier: String,
    pub subscription_status: String,
}

impl From<Organization> for ClaudeOrganization {
    fn from(organization: Organization) -> Self {
        ClaudeOrganization {
            organization: organization.name,
            seat_tier: title_case(&organization.seat_tier.replace('_', " ")),
            subscription_status: organization.subscription_status.replace('_', " "),
        }
    }
}

#[derive(Debug, Clone, Hash)]
pub struct ClaudeOrganizationSource {
    pub system_bus: SystemBus,
    pub key_file: PathBuf,
}

impl Source for ClaudeOrganizationSource {
    type Value = ClaudeOrganization;
    type SourceError = Error;

    const NAME: &'static str = "Claude organization";

    fn gate(&self) -> impl Stream<Item = Result<(), Self::SourceError>> + Send + 'static + use<> {
        login_online_gate(&self.system_bus, &self.key_file, LoginKind::Enterprise)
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

impl PolledSource for ClaudeOrganizationSource {
    const POLL_PERIOD: Duration = CLAUDE_ENTERPRISE_POLLING;

    type PollState = HttpJsonClient;

    async fn poll(
        &self,
        http_client: &mut HttpJsonClient,
    ) -> Result<ClaudeOrganization, Self::SourceError> {
        let http_client = http_client.clone();
        let key = self.key_file.clone();
        let PlanReply { reply: profile, .. } = oauth_api_requests::fetch::<Profile>(
            &http_client,
            &key,
            oauth_api_requests::PROFILE_URL,
        )
        .await?;
        Ok(profile.organization.into())
    }
}

#[derive(Debug, Clone, Hash)]
pub struct ClaudeEnterpriseSpendSource {
    pub system_bus: SystemBus,
    pub key_file: PathBuf,
}

impl Source for ClaudeEnterpriseSpendSource {
    type Value = ClaudeEnterpriseSpend;
    type SourceError = Error;

    const NAME: &'static str = "Enterprise credit spend";

    fn gate(&self) -> impl Stream<Item = Result<(), Self::SourceError>> + Send + 'static + use<> {
        login_online_gate(&self.system_bus, &self.key_file, LoginKind::Enterprise)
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

impl PolledSource for ClaudeEnterpriseSpendSource {
    const POLL_PERIOD: Duration = CLAUDE_ENTERPRISE_POLLING;

    type PollState = HttpJsonClient;

    async fn poll(
        &self,
        http_client: &mut HttpJsonClient,
    ) -> Result<ClaudeEnterpriseSpend, Self::SourceError> {
        let http_client = http_client.clone();
        let key = self.key_file.clone();
        let PlanReply { reply: usage, .. } =
            oauth_api_requests::fetch::<Usage>(&http_client, &key, oauth_api_requests::USAGE_URL)
                .await?;
        usage.spend.try_into()
    }
}

impl ClaudeEnterpriseSpend {
    #[must_use]
    pub fn quotas(&self, now: DateTime<Utc>) -> Vec<Quota> {
        let now = now.with_timezone(&Local);
        match self.limit {
            SpendLimit::Capped(_) => vec![
                CalendarSpan::month_containing(now.date_naive()).paced_quota(
                    "Claude monthly spend limit",
                    self.used_share,
                    now,
                ),
            ],
            SpendLimit::Uncapped => Vec::new(),
        }
    }
}

impl TryFrom<Spend> for ClaudeEnterpriseSpend {
    type Error = Error;

    fn try_from(spend: Spend) -> Result<Self, Self::Error> {
        let limit = match spend.limit {
            Some(limit) => SpendLimit::Capped(Money::try_from(limit)?),
            None => SpendLimit::Uncapped,
        };
        Ok(ClaudeEnterpriseSpend {
            status: if spend.enabled {
                ExtraStatus::Enabled
            } else {
                spend
                    .disabled_reason
                    .as_deref()
                    .map_or(ExtraStatus::Disabled, ExtraStatus::disabled_because)
            },
            used: Money::try_from(spend.used)?,
            limit,
            used_share: Ratio::new::<percent>(spend.percent),
        })
    }
}
