use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use serde::Deserialize;
use sottomano_app_integration::finished_commands::successful_stdout;
use tokio::process::Command;

use crate::ai_usage_spend::{
    ccusage_cli_reports::{Agent, BACKGROUND_SCOPE_ARGUMENTS, Error, PROGRAM},
    spend_money::{Money, usd},
    token_quantities::{TokenCount, TokenRate, token_breakdown::TokenBreakdown},
};

#[derive(Debug, Clone, PartialEq)]
pub struct BillingBlock {
    pub cost: Money,
    pub tokens: TokenBreakdown,
    pub ends_at: DateTime<Utc>,
    pub projection: BlockProjection,
}

#[derive(Debug, Clone, PartialEq)]
pub enum BlockProjection {
    Projected {
        cost_per_hour: Money,
        token_rate: TokenRate,
        projected_cost: Money,
        projected_tokens: TokenCount,
    },
    Unprojected,
}

#[derive(Deserialize)]
struct BlocksReport {
    blocks: Vec<Block>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Block {
    #[serde(rename = "costUSD")]
    cost_usd: Decimal,
    token_counts: TokenBreakdown,
    end_time: DateTime<Utc>,
    burn_rate: Option<BurnRate>,
    projection: Option<Projection>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct BurnRate {
    cost_per_hour: Decimal,
    tokens_per_minute_for_indicator: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Projection {
    total_cost: Decimal,
    total_tokens: TokenCount,
}

impl From<Block> for BillingBlock {
    fn from(block: Block) -> Self {
        let projection = match block.burn_rate {
            Some(burn_rate) => match block.projection {
                Some(projection) => BlockProjection::Projected {
                    cost_per_hour: usd(burn_rate.cost_per_hour),
                    token_rate: TokenRate::per_minute(burn_rate.tokens_per_minute_for_indicator),
                    projected_cost: usd(projection.total_cost),
                    projected_tokens: projection.total_tokens,
                },
                None => BlockProjection::Unprojected,
            },
            None => BlockProjection::Unprojected,
        };
        BillingBlock {
            cost: usd(block.cost_usd),
            tokens: block.token_counts,
            ends_at: block.end_time,
            projection,
        }
    }
}

pub async fn active_blocks(agent: Agent) -> Result<Vec<BillingBlock>, Error> {
    let mut args = agent.report_args("blocks");
    args.extend(["--active", "--json"]);
    decoded_blocks(&successful_stdout(
        PROGRAM,
        Command::new("systemd-run")
            .args(BACKGROUND_SCOPE_ARGUMENTS)
            .arg(PROGRAM)
            .args(args)
            .output()
            .await,
    )?)
}

fn decoded_blocks(report_json: &str) -> Result<Vec<BillingBlock>, Error> {
    let report: BlocksReport = serde_json::from_str(report_json)?;
    Ok(report.blocks.into_iter().map(BillingBlock::from).collect())
}

#[cfg(test)]
mod active_block_report_tests;
