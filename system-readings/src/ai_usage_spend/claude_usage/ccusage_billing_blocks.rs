use std::future::ready;

use chrono::{DateTime, Local, Utc};
use futures::{Stream, StreamExt, TryFutureExt};
use sottomano_toml_config::secrets::StoredSecret;

use super::{Error, local_log_samples};
use crate::{
    ReadCadence, Source,
    ai_usage_spend::{
        calendar_spend_forecast::SpendBudget,
        ccusage_cli_reports::{
            self, Agent, Period, RecentUsage, TRANSCRIPT_REREAD_MINIMUM_GAP,
            active_block_report::{self, BillingBlock},
        },
        claude_usage::SubscriptionCoverage,
        usage_quota::Quota,
    },
    source_loops::{ChangeTriggerStreams, RereadSchedule},
};

#[derive(Debug, Clone, PartialEq)]
pub struct ClaudeCcusagePeriods {
    pub recent: RecentUsage,
    pub budget: SpendBudget,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ClaudeLocalLogs {
    pub budget: SpendBudget,
    pub credentials: StoredSecret,
}

impl ClaudeCcusagePeriods {
    #[must_use]
    pub fn quotas(&self, now: DateTime<Utc>) -> Vec<Quota> {
        vec![self.recent.month.budget_quota(
            "Claude Code monthly budget",
            &self.budget,
            now.with_timezone(&Local),
        )]
    }
}

#[derive(Debug, Clone, Hash)]
pub struct ClaudeCcusagePeriodsSource {
    pub logs: ClaudeLocalLogs,
}

impl Source for ClaudeCcusagePeriodsSource {
    type Value = ClaudeCcusagePeriods;
    type SourceError = Error;

    const NAME: &'static str = "API-priced spend";

    fn read_values(
        self,
    ) -> impl Stream<Item = Result<ClaudeCcusagePeriods, Self::SourceError>> + Send + 'static {
        let logs = self.logs;
        local_log_samples(logs, SubscriptionCoverage::Uncovered, |logs| {
            ready(Ok(ccusage_cli_reports::transcript_changes(
                Agent::ClaudeCode,
            )
            .paced_rereads(
                TRANSCRIPT_REREAD_MINIMUM_GAP,
                move || ClaudeCcusagePeriods::read(logs.clone()),
                |_| ccusage_cli_reports::next_local_midnight(),
            )))
            .try_flatten_stream()
        })
        .fuse()
    }

    fn read_cadence(_value: &Self::Value) -> ReadCadence {
        ReadCadence::Pushed
    }
}

impl ClaudeCcusagePeriods {
    async fn read(logs: ClaudeLocalLogs) -> Result<Self, Error> {
        Ok(ClaudeCcusagePeriods {
            recent: ccusage_cli_reports::recent(Agent::ClaudeCode).await?,
            budget: logs.budget,
        })
    }
}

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

#[derive(Debug, Clone, PartialEq)]
pub struct ClaudeSpendToday {
    pub period: Period,
}

impl From<&ClaudeCcusagePeriods> for ClaudeSpendToday {
    fn from(periods: &ClaudeCcusagePeriods) -> Self {
        ClaudeSpendToday {
            period: periods.recent.today.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClaudeSpendThisWeek {
    pub period: Period,
}

impl From<&ClaudeCcusagePeriods> for ClaudeSpendThisWeek {
    fn from(periods: &ClaudeCcusagePeriods) -> Self {
        ClaudeSpendThisWeek {
            period: periods.recent.week.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClaudeSpendThisMonth {
    pub period: Period,
    pub budget: SpendBudget,
}

impl From<&ClaudeCcusagePeriods> for ClaudeSpendThisMonth {
    fn from(periods: &ClaudeCcusagePeriods) -> Self {
        ClaudeSpendThisMonth {
            period: periods.recent.month.clone(),
            budget: periods.budget.clone(),
        }
    }
}
