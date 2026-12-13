use std::future::ready;

use chrono::{DateTime, Local, Utc};
use futures::{Stream, StreamExt, stream};

use super::Error;
use crate::{
    PushedSource, Source,
    ai_usage_spend::{
        calendar_spend_forecast::SpendBudget,
        ccusage_cli_reports::{self, Agent, Period, TRANSCRIPT_REREAD_MINIMUM_GAP},
        usage_quota::Quota,
    },
    backing_service_availability::Availability,
    source_loops::ChangeTriggerStreams,
    system_protocol_clients::{peer_subscription::subscribed, shell_command_output},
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

impl Source for CopilotCcusage {
    type SourceError = Error;
    type SourceInputs = SpendBudget;

    const NAME: &'static str = "Copilot CLI spend";

    fn gate(
        _inputs: &Self::SourceInputs,
    ) -> impl Stream<Item = Result<(), Self::SourceError>> + Send + 'static + use<> {
        stream::once(ccusage_cli_reports::ccusage_availability()).map(|availability| {
            match availability {
                Availability::Available => Ok(()),
                Availability::Unavailable => {
                    Err(Error::Ccusage(ccusage_cli_reports::Error::Command(
                        shell_command_output::Error::NotInstalled {
                            program: ccusage_cli_reports::PROGRAM.to_owned(),
                        },
                    )))
                }
                .map(|_: Self| ()),
            }
        })
    }
}

impl PushedSource for CopilotCcusage {
    fn pushed_values(
        inputs: Self::SourceInputs,
    ) -> impl Stream<Item = Result<Self, Self::SourceError>> + Send + 'static {
        let budget: SpendBudget = inputs;
        subscribed(budget.clone(), |budget| {
            ready(Ok(ccusage_cli_reports::transcript_changes(
                Agent::CopilotCli,
            )
            .paced_rereads(
                TRANSCRIPT_REREAD_MINIMUM_GAP,
                move || Self::read(budget.clone()),
                |_| ccusage_cli_reports::next_local_midnight(),
            )))
        })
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
