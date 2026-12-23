use std::{path::PathBuf, time::Duration};

use chrono::{DateTime, Utc};
use futures::Stream;
use uom::si::{f64::Ratio, ratio::percent};

use super::{
    CopilotPlan, Error, QuotaReset, QuotaSnapshot, USER_POLLING, UserInfo, plan_online_gate,
    quota_reset, user_info,
};
use crate::{
    PolledSource, ReadCadence, Source,
    ai_usage_spend::{subscription_plan::SubscriptionPlan, usage_quota::Quota},
    source_loops::poll_loop,
    system_protocol_clients::{dbus_desktop_buses::SystemBus, http_json_client::HttpJsonClient},
};

#[derive(Debug, Clone, PartialEq)]
pub struct CopilotMetered {
    pub plan: SubscriptionPlan,
    pub quota: String,
    pub used: f64,
    pub limit: i64,
    pub remaining: f64,
    pub used_share: Ratio,
    pub reset: QuotaReset,
}

impl CopilotMetered {
    #[must_use]
    pub fn quotas(&self, now: DateTime<Utc>) -> Vec<Quota> {
        let QuotaReset::At(resets_at) = self.reset else {
            return Vec::new();
        };
        Quota::within_month_before("Copilot premium requests", self.used_share, resets_at, now)
            .into_iter()
            .collect()
    }
}

#[derive(Debug, Clone, Hash)]
pub struct CopilotMeteredSource {
    pub system_bus: SystemBus,
    pub key_file: PathBuf,
}

impl Source for CopilotMeteredSource {
    type Value = CopilotMetered;
    type SourceError = Error;

    const NAME: &'static str = "Copilot quota";

    fn gate(&self) -> impl Stream<Item = Result<(), Self::SourceError>> + Send + 'static + use<> {
        plan_online_gate(&self.system_bus, &self.key_file, CopilotPlan::Metered)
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

impl PolledSource for CopilotMeteredSource {
    const POLL_PERIOD: Duration = USER_POLLING;

    type PollState = HttpJsonClient;

    async fn poll(
        &self,
        http_client: &mut HttpJsonClient,
    ) -> Result<CopilotMetered, Self::SourceError> {
        let http_client = http_client.clone();
        let info = user_info(&http_client, &self.key_file).await?;
        let MeteredQuota { snapshot, label } = info.metered_quota().ok_or(Error::NoQuota)?;
        Ok(CopilotMetered {
            plan: info.plan(),
            quota: label.to_owned(),
            used: snapshot.used(),
            limit: snapshot.entitlement,
            remaining: snapshot.quota_remaining,
            used_share: Ratio::new::<percent>(100.0 - snapshot.percent_remaining),
            reset: quota_reset(&info),
        })
    }
}

struct MeteredQuota<'snapshot> {
    snapshot: &'snapshot QuotaSnapshot,
    label: &'static str,
}

impl UserInfo {
    fn metered_quota(&self) -> Option<MeteredQuota<'_>> {
        let snapshots = self.quota_snapshots.as_ref()?;
        snapshots
            .premium_interactions
            .as_ref()
            .filter(|snapshot| snapshot.has_usable_quota())
            .map(|snapshot| MeteredQuota {
                snapshot,
                label: "Premium requests",
            })
            .or_else(|| {
                snapshots
                    .chat
                    .as_ref()
                    .filter(|snapshot| snapshot.has_usable_quota())
                    .map(|snapshot| MeteredQuota {
                        snapshot,
                        label: "Chat",
                    })
            })
    }
}

impl QuotaSnapshot {
    fn has_usable_quota(&self) -> bool {
        self.has_quota && self.entitlement > 0
    }

    #[allow(clippy::cast_precision_loss)]
    fn used(&self) -> f64 {
        self.entitlement as f64 - self.quota_remaining
    }
}
