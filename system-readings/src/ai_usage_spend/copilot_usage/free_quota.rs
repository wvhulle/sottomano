use std::path::PathBuf;

use chrono::DateTime;
use futures::Stream;

use super::{CopilotPlan, Error, QuotaReset, plan_polls, user_info};
use crate::{
    SnapshotDelivery, SnapshotSource,
    ai_usage_spend::subscription_plan::SubscriptionPlan,
    system_protocol_clients::{
        dbus_desktop_buses::{OnBus, SystemBus},
        http_json_client::HttpJsonClient,
    },
};

#[derive(Debug, Clone, PartialEq)]
pub struct CopilotFree {
    pub plan: SubscriptionPlan,
    pub chat: i64,
    pub completions: i64,
    pub reset: QuotaReset,
}

impl SnapshotSource for CopilotFree {
    type Error = Error;
    type StreamInputs = OnBus<SystemBus, PathBuf>;

    const NAME: &'static str = "Copilot free quota";

    fn delivery_stream(
        inputs: OnBus<SystemBus, PathBuf>,
    ) -> impl Stream<Item = SnapshotDelivery<Self>> + Send {
        plan_polls(inputs, CopilotPlan::Free, Self::poll)
    }
}

impl CopilotFree {
    async fn poll(
        http_client: HttpJsonClient,
        key: OnBus<SystemBus, PathBuf>,
    ) -> Result<Self, Error> {
        let info = user_info(&http_client, &key.inputs).await?;
        let quotas = info.limited_user_quotas.as_ref().ok_or(Error::NoQuota)?;
        Ok(CopilotFree {
            plan: info.plan(),
            chat: quotas.chat,
            completions: quotas.completions,
            reset: info
                .limited_user_reset_date
                .filter(|epoch| *epoch > 0)
                .and_then(|epoch| DateTime::from_timestamp(epoch, 0))
                .map_or(QuotaReset::Unannounced, QuotaReset::At),
        })
    }
}
