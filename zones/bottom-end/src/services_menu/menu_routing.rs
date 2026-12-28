use sottomano_panel_nodes::group_indicators::node_tree::{
    MenuNode, NodeAction, NodeStateMessage, change_groups,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock, menu_handles::menu_group_keys::ServicesGroupKey,
};
use sottomano_toml_config::Config;

use super::{
    ServicesMenu, ci_runs_group::CiRunsMessage, clamav_protection_group::ClamavProtectionMessage,
    claude_usage_group::ClaudeUsageMessage, copilot_usage_group::CopilotUsageMessage,
    journal_events_group::JournalScopeMessage, llama_server_group::LlamaServerMessage,
    message_buses_group::MessageBusesMessage, openrouter_credit_group::OpenRouterCreditMessage,
    pending_upgrades_group::PendingUpgradesMessage, systemd_manager_group::SystemdManagerMessage,
};
use crate::{BottomEndZone, session_menu::SessionParentState};

#[derive(Debug, Clone)]
pub enum ServicesMenuMessage {
    LlamaServer(LlamaServerMessage),
    CiRuns(CiRunsMessage),
    ClaudeUsage(ClaudeUsageMessage),
    CopilotUsage(CopilotUsageMessage),
    OpenRouterCredit(OpenRouterCreditMessage),
    SystemdManager(SystemdManagerMessage),
    SystemJournal(JournalScopeMessage),
    UserJournal(JournalScopeMessage),
    ClamavProtection(ClamavProtectionMessage),
    PendingUpgrades(PendingUpgradesMessage),
    MessageBuses(MessageBusesMessage),
    Shared(NodeStateMessage),
}

impl MenuNode for ServicesMenu {
    type Zone = BottomEndZone;

    fn child_input<'node>(
        &'node self,
        _parent_state: SessionParentState<'node>,
        _config: &'node Config,
    ) -> Self::ChildInput<'node> {
    }

    fn update(
        &mut self,
        message: ServicesMenuMessage,
        _parent_state: SessionParentState<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ServicesMenuMessage> {
        let group_key = match &message {
            ServicesMenuMessage::LlamaServer(_) => ServicesGroupKey::LlamaServer,
            ServicesMenuMessage::CiRuns(_) => ServicesGroupKey::CiRuns,
            ServicesMenuMessage::ClaudeUsage(_) => ServicesGroupKey::ClaudeUsage,
            ServicesMenuMessage::CopilotUsage(_) => ServicesGroupKey::CopilotUsage,
            ServicesMenuMessage::OpenRouterCredit(_) => ServicesGroupKey::OpenRouterCredit,
            ServicesMenuMessage::SystemdManager(_) => ServicesGroupKey::SystemdManager,
            ServicesMenuMessage::SystemJournal(_) => ServicesGroupKey::SystemJournal,
            ServicesMenuMessage::UserJournal(_) => ServicesGroupKey::UserJournal,
            ServicesMenuMessage::ClamavProtection(_) => ServicesGroupKey::ClamavProtection,
            ServicesMenuMessage::PendingUpgrades(_) => ServicesGroupKey::PendingUpgrades,
            ServicesMenuMessage::MessageBuses(_) => ServicesGroupKey::MessageBuses,
            ServicesMenuMessage::Shared(shared) => {
                return change_groups(&mut self.groups, |key, group| {
                    group.state_changed(key, shared.clone(), (), config, clock)
                });
            }
        };
        match self.groups.get_mut(&group_key) {
            Some(group) => group.update(group_key, message, (), config, clock),
            None => NodeAction::None,
        }
    }
}
