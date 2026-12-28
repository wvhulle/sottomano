use corredo::popovers::MenuRowLayout;
use iced::{
    Alignment, Element, Subscription,
    widget::{Column, Row, Space},
};
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardOffer, CascadeGroup, DrawPlacement, NodeAction, NodeStateMessage, PanelNode, change_groups,
    panel_node::PanelNode as IndexedNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::{IndicatorKey, hover_card_body::shown_hover_card::HoverCard},
    menu_handles::{menu_group_keys::ServicesGroupKey, node_key::NodeKey},
};
use sottomano_toml_config::Config;

use super::{
    ServicesMenu, ci_runs_group::CiRunsMessage, clamav_protection_group::ClamavProtectionMessage,
    claude_usage_group::ClaudeUsageMessage, copilot_usage_group::CopilotUsageMessage,
    journal_events_group::JournalScopeMessage, llama_server_group::LlamaServerMessage,
    message_buses_group::MessageBusesMessage, openrouter_credit_group::OpenRouterCreditMessage,
    pending_upgrades_group::PendingUpgradesMessage, systemd_manager_group::SystemdManagerMessage,
};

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

impl PanelNode for ServicesMenu {
    type Message = ServicesMenuMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        (): (),
        (): (),
    ) -> Element<'node, ServicesMenuMessage> {
        match placement {
            DrawPlacement::IndicatorRow(layout) | DrawPlacement::GroupRow(layout) => {
                Column::with_children(self.group_views(
                    (),
                    config,
                    clock,
                    DrawPlacement::GroupRow(layout),
                ))
                .into()
            }
            DrawPlacement::PanelItem => {
                Row::with_children(self.group_views((), config, clock, DrawPlacement::PanelItem))
                    .align_y(Alignment::Center)
                    .into()
            }
            DrawPlacement::Handle(_) => Space::new().into(),
        }
    }

    fn update(
        &mut self,
        message: ServicesMenuMessage,
        config: &Config,
        clock: Clock,
        (): (),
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

    fn subscription(&self, config: &Config, (): ()) -> Subscription<ServicesMenuMessage> {
        self.group_subscriptions((), config)
    }
}

impl ServicesMenu {
    #[must_use]
    pub fn card(&self, key: &IndicatorKey, config: &Config, clock: Clock) -> Option<HoverCard> {
        match self.group_card(key, (), config, clock) {
            CardOffer::Card(hover_card) => Some(hover_card),
            CardOffer::NoCard => None,
        }
    }

    #[must_use]
    pub fn cascade_groups<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
        open_submenus: &[NodeKey],
    ) -> Vec<CascadeGroup<'node, ServicesMenuMessage>> {
        self.group_cascades((), config, clock, layout, open_submenus)
    }
}
