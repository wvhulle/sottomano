use std::{path::PathBuf, time::Duration};

use chrono::DateTime;
use futures::Stream;

use super::{CopilotPlan, Error, QuotaReset, USER_POLLING, plan_online_gate, user_info};
use crate::{
    PolledSource, ReadCadence, Source,
    ai_usage_spend::subscription_plan::SubscriptionPlan,
    source_loops::poll_loop,
    system_protocol_clients::{dbus_desktop_buses::SystemBus, http_json_client::HttpJsonClient},
};

#[derive(Debug, Clone, PartialEq)]
pub struct CopilotFree {
    pub plan: SubscriptionPlan,
    pub chat: i64,
    pub completions: i64,
    pub reset: QuotaReset,
}

#[derive(Debug, Clone, Hash)]
pub struct CopilotFreeSource {
    pub system_bus: SystemBus,
    pub key_file: PathBuf,
}

impl Source for CopilotFreeSource {
    type Value = CopilotFree;
    type SourceError = Error;

    const NAME: &'static str = "Copilot free quota";

    fn gate(&self) -> impl Stream<Item = Result<(), Self::SourceError>> + Send + 'static + use<> {
        plan_online_gate(&self.system_bus, &self.key_file, CopilotPlan::Free)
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

impl PolledSource for CopilotFreeSource {
    const POLL_PERIOD: Duration = USER_POLLING;

    type PollState = HttpJsonClient;

    async fn poll(
        &self,
        http_client: &mut HttpJsonClient,
    ) -> Result<CopilotFree, Self::SourceError> {
        let http_client = http_client.clone();
        let info = user_info(&http_client, &self.key_file).await?;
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
