use std::future::ready;

use chrono::{DateTime, Local, Utc};
use futures::{Stream, stream};

use super::Error;
use crate::{
    SnapshotFetch, SnapshotSource,
    ai_usage_spend::{
        calendar_spend_forecast::SpendBudget,
        ccusage_cli_reports::{self, Agent, Period, TRANSCRIPT_REREAD_MINIMUM_GAP},
        usage_quota::Quota,
    },
    backing_service_availability::AvailabilityStreams,
    delivery_cadence_drivers::{ChangeTriggerStreams, DeliveryCadence},
    system_protocol_clients::{protocol_peer_reconnects::subscribed, shell_command_output},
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

impl SnapshotSource for CopilotCcusage {
    type Error = Error;
    type StreamInputs = SpendBudget;

    const NAME: &'static str = "Copilot CLI spend";

    fn snapshot_stream(budget: SpendBudget) -> impl Stream<Item = SnapshotFetch<Self>> + Send {
        stream::once(ccusage_cli_reports::ccusage_availability()).while_available(
            move || {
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
            },
            || {
                Err(Error::Ccusage(ccusage_cli_reports::Error::Command(
                    shell_command_output::Error::NotInstalled {
                        program: ccusage_cli_reports::PROGRAM.to_owned(),
                    },
                )))
            },
        )
    }

    fn delivery_cadence(&self) -> DeliveryCadence {
        DeliveryCadence::LivePush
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
