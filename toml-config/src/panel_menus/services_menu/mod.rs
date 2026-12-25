pub mod spend_budget;
pub mod systemd;

use serde::{Deserialize, Serialize};

use self::{
    spend_budget::{ClaudeCodeBudgetConfig, CopilotCliBudgetConfig, OpenRouterBudgetConfig},
    systemd::SystemdConfig,
};
use crate::{percentage::Percentage, severity::SeverityLimits};

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct ServicesMenuConfig {
    pub budget_used: SeverityLimits<Percentage>,
    pub systemd: SystemdConfig,
    pub claude_usage: ClaudeCodeBudgetConfig,
    pub copilot_usage: CopilotCliBudgetConfig,
    pub openrouter_credit: OpenRouterBudgetConfig,
}

impl Default for ServicesMenuConfig {
    fn default() -> Self {
        Self {
            budget_used: SeverityLimits {
                warning: Percentage::known(75),
                critical: Percentage::known(90),
            },
            systemd: SystemdConfig::default(),
            claude_usage: ClaudeCodeBudgetConfig::default(),
            copilot_usage: CopilotCliBudgetConfig::default(),
            openrouter_credit: OpenRouterBudgetConfig::default(),
        }
    }
}
