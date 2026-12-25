pub mod active_block_report;

use std::{
    env,
    path::PathBuf,
    time::{Duration, Instant},
};

use chrono::{DateTime, Local, NaiveDate, TimeDelta, Utc};
use futures::Stream;
use rust_decimal::Decimal;
use serde::Deserialize;
use sottomano_app_integration::finished_commands::{self, successful_stdout};
use tokio::process::Command;

use crate::{
    ai_usage_spend::{
        calendar_spend_forecast::{CalendarSpan, SpendBudget},
        model_spend_ranking::{ModelRanking, ModelSpend},
        spend_money::{Money, usd},
        token_quantities::{TokenCount, token_breakdown::TokenBreakdown},
        usage_quota::Quota,
    },
    backing_service_availability::Availability,
    source_loops::{ChangeWatchFailure, RereadSchedule},
    system_protocol_clients::{
        command_availability::program_availability,
        inotify_directory_changes::{WatchTarget, changes},
        json_decode_failures::JsonDecodeFailure,
    },
};

pub(crate) const PROGRAM: &str = "ccusage";
pub const TRANSCRIPT_REREAD_MINIMUM_GAP: Duration = Duration::from_secs(60);

pub fn transcript_changes(
    agent: Agent,
) -> impl Stream<Item = Result<(), ChangeWatchFailure>> + Send {
    changes(
        agent
            .transcript_roots()
            .into_iter()
            .map(WatchTarget::OneLevelTree)
            .collect(),
    )
}

#[must_use]
pub fn next_local_midnight() -> RereadSchedule {
    let now = Local::now();
    let Some(tomorrow) = now.date_naive().succ_opt() else {
        return RereadSchedule::WaitForTrigger;
    };
    let Some(midnight_naive) = tomorrow.and_hms_opt(0, 0, 0) else {
        return RereadSchedule::WaitForTrigger;
    };
    let Some(midnight) = midnight_naive.and_local_timezone(Local).earliest() else {
        return RereadSchedule::WaitForTrigger;
    };
    let Ok(until_midnight) = (midnight - now).to_std() else {
        return RereadSchedule::WaitForTrigger;
    };
    RereadSchedule::RecheckAt(Instant::now() + until_midnight)
}

#[must_use]
pub fn monotonic_instant(moment: DateTime<Utc>) -> Instant {
    Instant::now()
        + (moment - Utc::now())
            .max(TimeDelta::zero())
            .to_std()
            .expect("a non-negative time delta fits a std duration")
}

#[derive(Debug, Clone, thiserror::Error)]
pub enum Error {
    #[error("{0}")]
    Command(#[from] finished_commands::Error),
    #[error("unexpected output: {0}")]
    Decode(JsonDecodeFailure),
}

impl From<serde_json::Error> for Error {
    fn from(decode_error: serde_json::Error) -> Self {
        Error::Decode(JsonDecodeFailure::from(decode_error))
    }
}

#[derive(Debug, Clone, Copy)]
pub enum Agent {
    ClaudeCode,
    CopilotCli,
}

impl Agent {
    fn transcript_roots(self) -> Vec<PathBuf> {
        let Some(home) = env::home_dir() else {
            return Vec::new();
        };
        match self {
            Agent::ClaudeCode => vec![
                home.join(".config/claude/projects"),
                home.join(".claude/projects"),
            ],
            Agent::CopilotCli => vec![home.join(".copilot/session-state")],
        }
    }

    fn report_args(self, period: &'static str) -> Vec<&'static str> {
        match self {
            Agent::ClaudeCode => vec!["claude", period],
            Agent::CopilotCli => vec!["copilot", period],
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Usage {
    pub tokens: TokenBreakdown,
    pub cost: Money,
    pub models: ModelRanking,
}

impl Usage {
    #[must_use]
    pub fn activity(&self) -> UsageActivity {
        if self.tokens.total_tokens() > TokenCount::default() || self.cost.is_positive() {
            UsageActivity::Active
        } else {
            UsageActivity::Idle
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Period {
    pub span: CalendarSpan,
    pub usage: Usage,
}

impl Period {
    #[must_use]
    pub fn projected_cost(&self, now: DateTime<Local>) -> Option<Money> {
        self.span.projected_cost(&self.usage.cost, now)
    }

    #[must_use]
    pub fn budget_quota(
        &self,
        label: &'static str,
        budget: &SpendBudget,
        now: DateTime<Local>,
    ) -> Quota {
        self.span.budget_quota(label, &self.usage.cost, budget, now)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RecentUsage {
    pub today: Period,
    pub week: Period,
    pub month: Period,
}

#[derive(Deserialize)]
struct DailyReport {
    daily: Vec<DayTotals>,
}

#[derive(Deserialize)]
struct DayTotals {
    date: NaiveDate,
    #[serde(flatten)]
    totals: Totals,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Totals {
    #[serde(flatten)]
    tokens: TokenBreakdown,
    total_cost: Decimal,
    model_breakdowns: Vec<ModelBreakdown>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ModelBreakdown {
    model_name: String,
    cost: Decimal,
    #[serde(flatten)]
    tokens: TokenBreakdown,
}

impl DailyReport {
    fn period(&self, span: CalendarSpan) -> Period {
        let days: Vec<&Totals> = self
            .daily
            .iter()
            .filter(|day| span.contains(day.date))
            .map(|day| &day.totals)
            .collect();
        Period {
            span,
            usage: Usage {
                tokens: days.iter().map(|totals| totals.tokens).sum(),
                cost: usd(days.iter().map(|totals| totals.total_cost).sum()),
                models: days
                    .iter()
                    .flat_map(|totals| &totals.model_breakdowns)
                    .map(|breakdown| ModelSpend {
                        model: breakdown.model_name.clone(),
                        cost: usd(breakdown.cost),
                        tokens: breakdown.tokens.total_tokens(),
                    })
                    .collect(),
            },
        }
    }

    fn recent(&self, today: NaiveDate) -> RecentUsage {
        RecentUsage {
            today: self.period(CalendarSpan::day(today)),
            week: self.period(CalendarSpan::week_containing(today)),
            month: self.period(CalendarSpan::month_containing(today)),
        }
    }
}

#[must_use]
pub fn ccusage_availability() -> Availability {
    program_availability(PROGRAM)
}

pub async fn recent(agent: Agent) -> Result<RecentUsage, Error> {
    let today = Local::now().date_naive();
    let since = CalendarSpan::week_containing(today)
        .since
        .min(CalendarSpan::month_containing(today).since);
    let raw = report(agent, "daily", &since.format("%Y%m%d").to_string()).await?;
    let report: DailyReport = serde_json::from_str(&raw)?;
    Ok(report.recent(today))
}

const BACKGROUND_SCOPE_ARGUMENTS: [&str; 6] = [
    "--user",
    "--scope",
    "--quiet",
    "--collect",
    "--slice=background.slice",
    "--",
];

async fn report(agent: Agent, period: &'static str, since: &str) -> Result<String, Error> {
    let mut args = agent.report_args(period);
    args.extend(["--since", since, "--json"]);
    Ok(successful_stdout(
        PROGRAM,
        Command::new("systemd-run")
            .args(BACKGROUND_SCOPE_ARGUMENTS)
            .arg(PROGRAM)
            .args(args)
            .output()
            .await,
    )?)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UsageActivity {
    Active,
    Idle,
}

#[cfg(test)]
mod daily_report_tests;
