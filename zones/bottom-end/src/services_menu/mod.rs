use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use sottomano_panel_nodes::group_indicators::node_tree::{MenuGroup, panel_node::PanelNode};
use sottomano_surfaces::menu_handles::{
    menu_group_keys::ServicesGroupKey, menu_labels::MenuLabel, zone_menu_keys::BottomEndMenuKey,
};

use self::menu_routing::ServicesMenuMessage;
pub mod ci_runs_group;
pub mod clamav_protection_group;
pub mod claude_usage_group;
pub mod copilot_usage_group;
pub mod discovered_systemd_services;
pub mod journal_events_group;
pub mod llama_server_group;
pub mod menu_routing;
pub mod message_buses_group;
pub mod model_spend_ranking_table;
pub mod most_used_model;
pub mod openrouter_credit_group;
pub mod pending_upgrades_group;
pub mod spend_forecast_basis;
pub mod spend_to_level;
pub mod systemd_manager_group;
pub mod token_breakdown_rows;

use sottomano_system_readings::systemd_units_journal::SystemdUnitScope;
use sottomano_toml_config::secrets::SecretPaths;

use self::{
    ci_runs_group::CiRunsGroup, clamav_protection_group::ClamavProtectionGroup,
    claude_usage_group::ClaudeUsageGroup, copilot_usage_group::CopilotUsageGroup,
    journal_events_group::JournalScopeGroup, llama_server_group::LlamaServerGroup,
    message_buses_group::MessageBusesGroup, openrouter_credit_group::OpenRouterCreditGroup,
    pending_upgrades_group::PendingUpgradesGroup, systemd_manager_group::SystemdManagerGroup,
};

pub struct ServicesMenu {
    pub groups: BTreeMap<ServicesGroupKey, Box<dyn MenuGroup<ServicesMenu>>>,
}

impl ServicesMenu {
    #[must_use]
    pub fn new(secrets: &SecretPaths) -> Self {
        let SecretPaths {
            claude_code_oauth,
            gh_auth_token,
            openrouter_management,
            ..
        } = secrets.clone();
        let groups: [(ServicesGroupKey, Box<dyn MenuGroup<ServicesMenu>>); 11] = [
            (
                ServicesGroupKey::LlamaServer,
                Box::new(LlamaServerGroup::default()),
            ),
            (ServicesGroupKey::CiRuns, Box::new(CiRunsGroup::default())),
            (
                ServicesGroupKey::ClaudeUsage,
                Box::new(ClaudeUsageGroup::from(claude_code_oauth)),
            ),
            (
                ServicesGroupKey::CopilotUsage,
                Box::new(CopilotUsageGroup::from(gh_auth_token)),
            ),
            (
                ServicesGroupKey::OpenRouterCredit,
                Box::new(OpenRouterCreditGroup::from(openrouter_management)),
            ),
            (
                ServicesGroupKey::SystemdManager,
                Box::new(SystemdManagerGroup::default()),
            ),
            (
                ServicesGroupKey::SystemJournal,
                Box::new(JournalScopeGroup::from(SystemdUnitScope::SystemWide)),
            ),
            (
                ServicesGroupKey::UserJournal,
                Box::new(JournalScopeGroup::from(SystemdUnitScope::UserSession)),
            ),
            (
                ServicesGroupKey::ClamavProtection,
                Box::new(ClamavProtectionGroup::default()),
            ),
            (
                ServicesGroupKey::PendingUpgrades,
                Box::new(PendingUpgradesGroup::default()),
            ),
            (
                ServicesGroupKey::MessageBuses,
                Box::new(MessageBusesGroup::default()),
            ),
        ];
        Self {
            groups: BTreeMap::from(groups),
        }
    }
}

impl Index<ServicesGroupKey> for ServicesMenu {
    type Output = dyn MenuGroup<ServicesMenu>;

    fn index(&self, key: ServicesGroupKey) -> &Self::Output {
        self.groups[&key].as_ref()
    }
}

impl Display for ServicesMenu {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(MenuLabel::from(BottomEndMenuKey::Services).title)
    }
}

impl PanelNode for ServicesMenu {
    type ChildKey = ServicesGroupKey;
    type Child = dyn MenuGroup<ServicesMenu>;
    type ChildMessage = ServicesMenuMessage;
    type ChildInput<'parent> = ();
    type Message = ServicesMenuMessage;

    fn child_keys(&self) -> impl Iterator<Item = ServicesGroupKey> {
        self.groups.keys().copied()
    }
}
