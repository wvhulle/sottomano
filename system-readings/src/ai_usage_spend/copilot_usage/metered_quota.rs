use std::{path::PathBuf, time::Duration};

use chrono::{DateTime, Utc};
use futures::Stream;
use uom::si::{f64::Ratio, ratio::percent};

use super::{
    CopilotPlan, Error, QuotaReset, QuotaSnapshot, USER_POLLING, UserInfo, plan_online_gate,
    quota_reset, user_info,
};
use crate::{
    PolledSource, Source,
    ai_usage_spend::{subscription_plan::SubscriptionPlan, usage_quota::Quota},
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

impl Source for CopilotMetered {
    type SourceError = Error;
    type SourceInputs = OnBus<SystemBus, PathBuf>;

    const NAME: &'static str = "Copilot quota";

    fn gate(
        account: &Self::SourceInputs,
    ) -> impl Stream<Item = Result<(), Self::SourceError>> + Send + 'static + use<> {
        plan_online_gate(account, CopilotPlan::Metered)
    }
}

impl PolledSource for CopilotMetered {
    const POLL_PERIOD: Duration = USER_POLLING;

    type PollState = HttpJsonClient;

    async fn poll(
        account: &Self::SourceInputs,
        http_client: &mut HttpJsonClient,
    ) -> Result<Self, Self::SourceError> {
        Self::poll(http_client.clone(), account.clone()).await
    }
}

impl CopilotMetered {
    async fn poll(
        http_client: HttpJsonClient,
        key: OnBus<SystemBus, PathBuf>,
    ) -> Result<Self, Error> {
        let info = user_info(&http_client, &key.inputs).await?;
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
