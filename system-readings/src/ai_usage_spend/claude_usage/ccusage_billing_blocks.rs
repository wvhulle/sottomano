use std::future::ready;

use chrono::{DateTime, Local, Utc};
use futures::Stream;
use sottomano_toml_config::secrets::StoredSecret;

use super::{Error, local_log_samples};
use crate::{
    PushedSource, Source,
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
    system_protocol_clients::peer_subscription::subscribed,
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

impl Source for ClaudeCcusagePeriods {
    type SourceError = Error;
    type SourceInputs = ClaudeLocalLogs;

    const NAME: &'static str = "API-priced spend";
}

impl PushedSource for ClaudeCcusagePeriods {
    fn pushed_values(
        logs: ClaudeLocalLogs,
    ) -> impl Stream<Item = Result<Self, Self::SourceError>> + Send + 'static {
        local_log_samples(logs, SubscriptionCoverage::Uncovered, |logs| {
            subscribed(logs, |logs| {
                ready(Ok(ccusage_cli_reports::transcript_changes(
                    Agent::ClaudeCode,
                )
                .paced_rereads(
                    TRANSCRIPT_REREAD_MINIMUM_GAP,
                    move || Self::read(logs.clone()),
                    |_| ccusage_cli_reports::next_local_midnight(),
                )))
            })
        })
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

impl Source for ClaudeCcusageBlock {
    type SourceError = Error;
    type SourceInputs = ClaudeLocalLogs;

    const NAME: &'static str = "5-hour block spend";
}

impl PushedSource for ClaudeCcusageBlock {
    fn pushed_values(
        logs: ClaudeLocalLogs,
    ) -> impl Stream<Item = Result<Self, Self::SourceError>> + Send + 'static {
        local_log_samples(logs, SubscriptionCoverage::Uncovered, |_| {
            subscribed((), |()| {
                ready(Ok(ccusage_cli_reports::transcript_changes(
                    Agent::ClaudeCode,
                )
                .paced_rereads(
                    TRANSCRIPT_REREAD_MINIMUM_GAP,
                    Self::read,
                    |block| match block {
                        Ok(ClaudeCcusageBlock::Active(active)) => RereadSchedule::RecheckAt(
                            ccusage_cli_reports::monotonic_instant(active.ends_at),
                        ),
                        Ok(ClaudeCcusageBlock::NoActiveBlock) | Err(_) => {
                            RereadSchedule::WaitForTrigger
                        }
                    },
                )))
            })
        })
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
