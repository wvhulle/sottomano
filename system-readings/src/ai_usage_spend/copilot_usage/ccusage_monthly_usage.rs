use std::future::ready;

use chrono::{DateTime, Local, Utc};
use futures::{Stream, StreamExt, TryFutureExt, stream};
use sottomano_app_integration::finished_commands::{self};

use super::Error;
use crate::{
    ReadCadence, Source,
    ai_usage_spend::{
        calendar_spend_forecast::SpendBudget,
        ccusage_cli_reports::{self, Agent, Period, TRANSCRIPT_REREAD_MINIMUM_GAP},
        usage_quota::Quota,
    },
    backing_service_availability::Availability,
    source_loops::ChangeTriggerStreams,
};

#[derive(Debug, Clone, PartialEq)]
pub struct CopilotCcusage {
    pub period: Period,
    pub budget: SpendBudget,
}

impl CopilotCcusage {
    #[must_use]
    pub fn quotas(&self, now: DateTime<Utc>) -> Vec<Quota> {
        vec![self.period.budget_quota(
            "Copilot CLI monthly budget",
            &self.budget,
            now.with_timezone(&Local),
        )]
    }
}

#[derive(Debug, Clone, Hash)]
pub struct CopilotCcusageSource {
    pub spend_budget: SpendBudget,
}

impl Source for CopilotCcusageSource {
    type Value = CopilotCcusage;
    type SourceError = Error;

    const NAME: &'static str = "Copilot CLI spend";

    fn gate(&self) -> impl Stream<Item = Result<(), Self::SourceError>> + Send + 'static + use<> {
        stream::once(ready(ccusage_cli_reports::ccusage_availability())).map(|availability| {
            match availability {
                Availability::Available => Ok(()),
                Availability::Unavailable => {
                    Err(Error::Ccusage(ccusage_cli_reports::Error::Command(
                        finished_commands::Error::NotInstalled {
                            program: ccusage_cli_reports::PROGRAM.to_owned(),
                        },
                    )))
                }
                .map(|_: CopilotCcusage| ()),
            }
        })
    }

    fn read_values(
        self,
    ) -> impl Stream<Item = Result<CopilotCcusage, Self::SourceError>> + Send + 'static {
        let budget = self.spend_budget;
        ready(Ok(ccusage_cli_reports::transcript_changes(
            Agent::CopilotCli,
        )
        .paced_rereads(
            TRANSCRIPT_REREAD_MINIMUM_GAP,
            move || CopilotCcusage::read(budget.clone().clone()),
            |_| ccusage_cli_reports::next_local_midnight(),
        )))
        .try_flatten_stream()
        .fuse()
    }

    fn read_cadence(_value: &Self::Value) -> ReadCadence {
        ReadCadence::Pushed
    }
}

impl CopilotCcusage {
    async fn read(budget: SpendBudget) -> Result<Self, Error> {
        let recent = ccusage_cli_reports::recent(Agent::CopilotCli).await?;
        Ok(CopilotCcusage {
            period: recent.month,
            budget,
        })
    }
}
