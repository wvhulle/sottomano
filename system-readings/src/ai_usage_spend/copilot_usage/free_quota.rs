use std::{path::PathBuf, time::Duration};

use chrono::DateTime;
use futures::Stream;

use super::{CopilotPlan, Error, QuotaReset, USER_POLLING, plan_online_gate, user_info};
use crate::{
    PolledSource, Source,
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

impl Source for CopilotFree {
    type SourceError = Error;
    type SourceInputs = OnBus<SystemBus, PathBuf>;

    const NAME: &'static str = "Copilot free quota";

    fn gate(
        account: &Self::SourceInputs,
    ) -> impl Stream<Item = Result<(), Self::SourceError>> + Send + 'static + use<> {
        plan_online_gate(account, CopilotPlan::Free)
    }
}

impl PolledSource for CopilotFree {
    const POLL_PERIOD: Duration = USER_POLLING;

    type PollState = HttpJsonClient;

    async fn poll(
        account: &Self::SourceInputs,
        http_client: &mut HttpJsonClient,
    ) -> Result<Self, Self::SourceError> {
        Self::poll(http_client.clone(), account.clone()).await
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
