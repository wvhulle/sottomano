use std::path::PathBuf;

use chrono::{DateTime, Utc};
use futures::Stream;
use uom::si::{f64::Ratio, ratio::percent};

use super::{
    CopilotPlan, Error, QuotaReset, QuotaSnapshot, USER_POLLING, UserInfo, plan_polls, quota_reset,
    user_info,
};
use crate::{
    SnapshotFetch, SnapshotSource,
    ai_usage_spend::{subscription_plan::SubscriptionPlan, usage_quota::Quota},
    delivery_cadence_drivers::DeliveryCadence,
    system_protocol_clients::{
        dbus_desktop_buses::{OnBus, SystemBus},
        http_json_client::HttpJsonClient,
    },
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

impl SnapshotSource for CopilotMetered {
    type Error = Error;
    type StreamInputs = OnBus<SystemBus, PathBuf>;

    const NAME: &'static str = "Copilot quota";

    fn snapshot_stream(
        inputs: OnBus<SystemBus, PathBuf>,
    ) -> impl Stream<Item = SnapshotFetch<Self>> + Send {
        plan_polls(inputs, CopilotPlan::Metered, Self::poll)
    }

    fn delivery_cadence(&self) -> DeliveryCadence {
        DeliveryCadence::PeriodicPolling(USER_POLLING)
    }
}

impl CopilotMetered {
    async fn poll(
        http_client: HttpJsonClient,
        key: OnBus<SystemBus, PathBuf>,
    ) -> Result<Self, Error> {
        let info = user_info(&http_client, &key.inputs).await?;
        let (snapshot, label) = info.metered_quota().ok_or(Error::NoQuota)?;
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

impl UserInfo {
    fn metered_quota(&self) -> Option<(&QuotaSnapshot, &'static str)> {
        let snapshots = self.quota_snapshots.as_ref()?;
        usable(snapshots.premium_interactions.as_ref(), "Premium requests")
            .or_else(|| usable(snapshots.chat.as_ref(), "Chat"))
    }
}

impl QuotaSnapshot {
    #[allow(clippy::cast_precision_loss)]
    fn used(&self) -> f64 {
        self.entitlement as f64 - self.quota_remaining
    }
}

fn usable<'snapshot>(
    snapshot: Option<&'snapshot QuotaSnapshot>,
    label: &'static str,
) -> Option<(&'snapshot QuotaSnapshot, &'static str)> {
    snapshot
        .filter(|snap| snap.has_quota && snap.entitlement > 0)
        .map(|snap| (snap, label))
}
