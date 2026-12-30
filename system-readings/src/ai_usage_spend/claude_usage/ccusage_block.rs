use futures::{Stream, StreamExt};

use super::{
    Error,
    ccusage_local_logs::{ClaudeLocalLogs, local_log_samples},
};
use crate::{
    ReadCadence, Source,
    ai_usage_spend::{
        ccusage_cli_reports::{
            self, Agent, TRANSCRIPT_REREAD_MINIMUM_GAP,
            active_block_report::{self, BillingBlock},
        },
        claude_usage::SubscriptionCoverage,
    },
    source_loops::{ChangeTriggerStreams, RereadSchedule},
};

#[derive(Debug, Clone, PartialEq)]
pub enum ClaudeCcusageBlock {
    Active(BillingBlock),
    NoActiveBlock,
}

#[derive(Debug, Clone, Hash)]
pub struct ClaudeCcusageBlockSource {
    pub logs: ClaudeLocalLogs,
}

impl Source for ClaudeCcusageBlockSource {
    type Value = ClaudeCcusageBlock;
    type SourceError = Error;

    const NAME: &'static str = "5-hour block spend";

    fn read_values(
        self,
    ) -> impl Stream<Item = Result<ClaudeCcusageBlock, Self::SourceError>> + Send + 'static {
        let logs = self.logs;
        local_log_samples(logs, SubscriptionCoverage::Uncovered, |_| {
            ccusage_cli_reports::transcript_changes(Agent::ClaudeCode).paced_rereads(
                TRANSCRIPT_REREAD_MINIMUM_GAP,
                ClaudeCcusageBlock::read,
                |block| match block {
                    Ok(ClaudeCcusageBlock::Active(active)) => RereadSchedule::RecheckAt(
                        ccusage_cli_reports::monotonic_instant(active.ends_at),
                    ),
                    Ok(ClaudeCcusageBlock::NoActiveBlock) | Err(_) => {
                        RereadSchedule::WaitForTrigger
                    }
                },
            )
        })
        .fuse()
    }

    fn read_cadence(_value: &Self::Value) -> ReadCadence {
        ReadCadence::Pushed
    }
}

impl ClaudeCcusageBlock {
    async fn read() -> Result<Self, Error> {
        Ok(active_block_report::active_blocks(Agent::ClaudeCode)
            .await?
            .into_iter()
            .next()
            .map_or(
                ClaudeCcusageBlock::NoActiveBlock,
                ClaudeCcusageBlock::Active,
            ))
    }
}
