pub mod ci_runs_group;
pub mod clamav_protection_group;
pub mod claude_usage_group;
pub mod copilot_usage_group;
pub mod journal_events_group;
pub mod llama_server_group;
pub mod menu_routing;
pub mod message_buses_group;
pub mod most_used_model;
pub mod openrouter_credit_group;
pub mod pending_upgrades_group;
pub mod spend_forecast_basis;
pub mod spend_to_level;
pub mod systemd_manager_group;
pub mod token_breakdown_rows;

use sottomano_panel_nodes::group_indicators::node_tree::{
    DrawPlacement, NodeValue, PinState, Presence,
};
use sottomano_surfaces::hover_cards::latest_source_value::LatestSourceValue;
use sottomano_system_readings::{Source, systemd_units_journal::SystemdUnitScope};
use sottomano_toml_config::secrets::StoredSecret;

use self::{
    ci_runs_group::CiRunsGroup, clamav_protection_group::ClamavProtectionGroup,
    claude_usage_group::ClaudeUsageGroup, copilot_usage_group::CopilotUsageGroup,
    journal_events_group::JournalScopeGroup, llama_server_group::LlamaServerGroup,
    message_buses_group::MessageBusesGroup, openrouter_credit_group::OpenRouterCreditGroup,
    pending_upgrades_group::PendingUpgradesGroup, systemd_manager_group::SystemdManagerGroup,
};

pub fn snapshot_presence<Snapshot: Source>(
    snapshot: &LatestSourceValue<Snapshot>,
    listed: impl FnOnce(&Snapshot::Value) -> Presence,
) -> Presence {
    match NodeValue::from(snapshot) {
        NodeValue::Fresh(value) | NodeValue::Stale(value) => listed(value),
        NodeValue::Missing(cause) => cause.presence(),
        NodeValue::Valueless => Presence::Listed,
    }
}

#[must_use]
pub fn row_shown(place: DrawPlacement, presence: Presence, pin: PinState) -> bool {
    match (presence, place) {
        (Presence::Unlisted, _) => false,
        (Presence::Listed, DrawPlacement::PanelItem) => pin == PinState::Pinned,
        (
            Presence::Listed,
            DrawPlacement::MenuRow(_) | DrawPlacement::MenuHeader(_) | DrawPlacement::Handle(_),
        ) => true,
    }
}

pub struct ServicesMenu {
    pub llama_server: LlamaServerGroup,
    pub ci_runs: CiRunsGroup,
    pub claude_usage: ClaudeUsageGroup,
    pub copilot_usage: CopilotUsageGroup,
    pub openrouter_credit: OpenRouterCreditGroup,
    pub systemd_manager: SystemdManagerGroup,
    pub system_journal: JournalScopeGroup,
    pub user_journal: JournalScopeGroup,
    pub clamav_protection: ClamavProtectionGroup,
    pub pending_upgrades: PendingUpgradesGroup,
    pub message_buses: MessageBusesGroup,
}

impl ServicesMenu {
    #[must_use]
    pub fn new(
        claude_code_oauth: StoredSecret,
        gh_auth_token: StoredSecret,
        openrouter_management: StoredSecret,
    ) -> Self {
        Self {
            llama_server: LlamaServerGroup::default(),
            ci_runs: CiRunsGroup::default(),
            claude_usage: ClaudeUsageGroup::new(claude_code_oauth),
            copilot_usage: CopilotUsageGroup::new(gh_auth_token),
            openrouter_credit: OpenRouterCreditGroup::new(openrouter_management),
            systemd_manager: SystemdManagerGroup::default(),
            system_journal: JournalScopeGroup::from(SystemdUnitScope::SystemWide),
            user_journal: JournalScopeGroup::from(SystemdUnitScope::UserSession),
            clamav_protection: ClamavProtectionGroup::default(),
            pending_upgrades: PendingUpgradesGroup::default(),
            message_buses: MessageBusesGroup::default(),
        }
    }
}
