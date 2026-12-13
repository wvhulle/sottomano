use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize, PartialEq, Eq, Hash, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct ClaudeCodeBudgetConfig {
    pub monthly_budget_usd: u32,
}

impl Default for ClaudeCodeBudgetConfig {
    fn default() -> Self {
        Self {
            monthly_budget_usd: 200,
        }
    }
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq, Hash, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct CopilotCliBudgetConfig {
    pub monthly_budget_usd: u32,
}

impl Default for CopilotCliBudgetConfig {
    fn default() -> Self {
        Self {
            monthly_budget_usd: 40,
        }
    }
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq, Hash, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct OpenRouterBudgetConfig {
    pub monthly_budget_usd: u32,
    pub daily_warning_usd: u32,
    pub max_input_usd_per_million_tokens: Decimal,
    pub max_output_usd_per_million_tokens: Decimal,
}

impl Default for OpenRouterBudgetConfig {
    fn default() -> Self {
        Self {
            monthly_budget_usd: 20,
            daily_warning_usd: 5,
            max_input_usd_per_million_tokens: Decimal::from(4),
            max_output_usd_per_million_tokens: Decimal::from(4),
        }
    }
}
