use std::iter;

use corredo::popovers::MenuRowLayout;
use iced::{
    Alignment, Element, Subscription,
    widget::{Column, Row, Space},
};
use sottomano_panel_nodes::group_indicators::node_tree::{
    CascadeGroup, DrawPlacement, NodeAction, NodeStateMessage, PanelNode, Presence,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::{IndicatorKey, hover_card_body::shown_hover_card::HoverCard},
    indicator_group_identity::{IndicatorGroupFamily, NodeName},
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
        _from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, ServicesMenuMessage> {
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => {
                Column::with_children([
                    self.llama_server
                        .view(config, clock, DrawPlacement::MenuHeader(layout), (), ())
                        .map(ServicesMenuMessage::LlamaServer),
                    self.ci_runs
                        .view(config, clock, DrawPlacement::MenuHeader(layout), (), ())
                        .map(ServicesMenuMessage::CiRuns),
                    self.claude_usage
                        .view(config, clock, DrawPlacement::MenuHeader(layout), (), ())
                        .map(ServicesMenuMessage::ClaudeUsage),
                    self.copilot_usage
                        .view(config, clock, DrawPlacement::MenuHeader(layout), (), ())
                        .map(ServicesMenuMessage::CopilotUsage),
                    self.openrouter_credit
                        .view(config, clock, DrawPlacement::MenuHeader(layout), (), ())
                        .map(ServicesMenuMessage::OpenRouterCredit),
                    self.systemd_manager
                        .view(config, clock, DrawPlacement::MenuHeader(layout), (), ())
                        .map(ServicesMenuMessage::SystemdManager),
                    self.system_journal
                        .view(config, clock, DrawPlacement::MenuHeader(layout), (), ())
                        .map(ServicesMenuMessage::SystemJournal),
                    self.user_journal
                        .view(config, clock, DrawPlacement::MenuHeader(layout), (), ())
                        .map(ServicesMenuMessage::UserJournal),
                    self.clamav_protection
                        .view(config, clock, DrawPlacement::MenuHeader(layout), (), ())
                        .map(ServicesMenuMessage::ClamavProtection),
                    self.pending_upgrades
                        .view(config, clock, DrawPlacement::MenuHeader(layout), (), ())
                        .map(ServicesMenuMessage::PendingUpgrades),
                    self.message_buses
                        .view(config, clock, DrawPlacement::MenuHeader(layout), (), ())
                        .map(ServicesMenuMessage::MessageBuses),
                ])
                .into()
            }
            DrawPlacement::PanelItem => Row::with_children([
                self.llama_server
                    .view(config, clock, DrawPlacement::PanelItem, (), ())
                    .map(ServicesMenuMessage::LlamaServer),
                self.ci_runs
                    .view(config, clock, DrawPlacement::PanelItem, (), ())
                    .map(ServicesMenuMessage::CiRuns),
                self.claude_usage
                    .view(config, clock, DrawPlacement::PanelItem, (), ())
                    .map(ServicesMenuMessage::ClaudeUsage),
                self.copilot_usage
                    .view(config, clock, DrawPlacement::PanelItem, (), ())
                    .map(ServicesMenuMessage::CopilotUsage),
                self.openrouter_credit
                    .view(config, clock, DrawPlacement::PanelItem, (), ())
                    .map(ServicesMenuMessage::OpenRouterCredit),
                self.systemd_manager
                    .view(config, clock, DrawPlacement::PanelItem, (), ())
                    .map(ServicesMenuMessage::SystemdManager),
                self.system_journal
                    .view(config, clock, DrawPlacement::PanelItem, (), ())
                    .map(ServicesMenuMessage::SystemJournal),
                self.user_journal
                    .view(config, clock, DrawPlacement::PanelItem, (), ())
                    .map(ServicesMenuMessage::UserJournal),
                self.clamav_protection
                    .view(config, clock, DrawPlacement::PanelItem, (), ())
                    .map(ServicesMenuMessage::ClamavProtection),
                self.pending_upgrades
                    .view(config, clock, DrawPlacement::PanelItem, (), ())
                    .map(ServicesMenuMessage::PendingUpgrades),
                self.message_buses
                    .view(config, clock, DrawPlacement::PanelItem, (), ())
                    .map(ServicesMenuMessage::MessageBuses),
            ])
            .align_y(Alignment::Center)
            .into(),
            DrawPlacement::Handle(_) => Space::new().into(),
        }
    }

    fn update(
        &mut self,
        message: ServicesMenuMessage,
        config: &Config,
        clock: Clock,
        _parent_state: Self::ParentState<'_>,
    ) -> NodeAction<ServicesMenuMessage> {
        match message {
            ServicesMenuMessage::LlamaServer(message) => self
                .llama_server
                .update(message, config, clock, ())
                .map(ServicesMenuMessage::LlamaServer),
            ServicesMenuMessage::CiRuns(message) => self
                .ci_runs
                .update(message, config, clock, ())
                .map(ServicesMenuMessage::CiRuns),
            ServicesMenuMessage::ClaudeUsage(message) => self
                .claude_usage
                .update(message, config, clock, ())
                .map(ServicesMenuMessage::ClaudeUsage),
            ServicesMenuMessage::CopilotUsage(message) => self
                .copilot_usage
                .update(message, config, clock, ())
                .map(ServicesMenuMessage::CopilotUsage),
            ServicesMenuMessage::OpenRouterCredit(message) => self
                .openrouter_credit
                .update(message, config, clock, ())
                .map(ServicesMenuMessage::OpenRouterCredit),
            ServicesMenuMessage::SystemdManager(message) => self
                .systemd_manager
                .update(message, config, clock, ())
                .map(ServicesMenuMessage::SystemdManager),
            ServicesMenuMessage::SystemJournal(message) => self
                .system_journal
                .update(message, config, clock, ())
                .map(ServicesMenuMessage::SystemJournal),
            ServicesMenuMessage::UserJournal(message) => self
                .user_journal
                .update(message, config, clock, ())
                .map(ServicesMenuMessage::UserJournal),
            ServicesMenuMessage::ClamavProtection(message) => self
                .clamav_protection
                .update(message, config, clock, ())
                .map(ServicesMenuMessage::ClamavProtection),
            ServicesMenuMessage::PendingUpgrades(message) => self
                .pending_upgrades
                .update(message, config, clock, ())
                .map(ServicesMenuMessage::PendingUpgrades),
            ServicesMenuMessage::MessageBuses(message) => self
                .message_buses
                .update(message, config, clock, ())
                .map(ServicesMenuMessage::MessageBuses),
            ServicesMenuMessage::Shared(shared) => {
                let restore = || shared.clone();
                NodeAction::Batch(vec![
                    self.llama_server
                        .update(LlamaServerMessage::State(restore()), config, clock, ())
                        .map(ServicesMenuMessage::LlamaServer),
                    self.ci_runs
                        .update(CiRunsMessage::State(restore()), config, clock, ())
                        .map(ServicesMenuMessage::CiRuns),
                    self.claude_usage
                        .update(ClaudeUsageMessage::State(restore()), config, clock, ())
                        .map(ServicesMenuMessage::ClaudeUsage),
                    self.copilot_usage
                        .update(CopilotUsageMessage::State(restore()), config, clock, ())
                        .map(ServicesMenuMessage::CopilotUsage),
                    self.openrouter_credit
                        .update(OpenRouterCreditMessage::State(restore()), config, clock, ())
                        .map(ServicesMenuMessage::OpenRouterCredit),
                    self.systemd_manager
                        .update(SystemdManagerMessage::State(restore()), config, clock, ())
                        .map(ServicesMenuMessage::SystemdManager),
                    self.system_journal
                        .update(JournalScopeMessage::State(restore()), config, clock, ())
                        .map(ServicesMenuMessage::SystemJournal),
                    self.user_journal
                        .update(JournalScopeMessage::State(restore()), config, clock, ())
                        .map(ServicesMenuMessage::UserJournal),
                    self.clamav_protection
                        .update(ClamavProtectionMessage::State(restore()), config, clock, ())
                        .map(ServicesMenuMessage::ClamavProtection),
                    self.pending_upgrades
                        .update(PendingUpgradesMessage::State(restore()), config, clock, ())
                        .map(ServicesMenuMessage::PendingUpgrades),
                    self.message_buses
                        .update(MessageBusesMessage::State(restore()), config, clock, ())
                        .map(ServicesMenuMessage::MessageBuses),
                ])
            }
        }
    }

    fn subscription(
        &self,
        config: &Config,
        _parent_state: Self::ParentState<'_>,
    ) -> Subscription<ServicesMenuMessage> {
        Subscription::batch([
            self.llama_server
                .subscription(config, ())
                .map(ServicesMenuMessage::LlamaServer),
            self.ci_runs
                .subscription(config, ())
                .map(ServicesMenuMessage::CiRuns),
            self.claude_usage
                .subscription(config, ())
                .map(ServicesMenuMessage::ClaudeUsage),
            self.copilot_usage
                .subscription(config, ())
                .map(ServicesMenuMessage::CopilotUsage),
            self.openrouter_credit
                .subscription(config, ())
                .map(ServicesMenuMessage::OpenRouterCredit),
            self.systemd_manager
                .subscription(config, ())
                .map(ServicesMenuMessage::SystemdManager),
            self.system_journal
                .subscription(config, ())
                .map(ServicesMenuMessage::SystemJournal),
            self.user_journal
                .subscription(config, ())
                .map(ServicesMenuMessage::UserJournal),
            self.clamav_protection
                .subscription(config, ())
                .map(ServicesMenuMessage::ClamavProtection),
            self.pending_upgrades
                .subscription(config, ())
                .map(ServicesMenuMessage::PendingUpgrades),
            self.message_buses
                .subscription(config, ())
                .map(ServicesMenuMessage::MessageBuses),
        ])
    }
}

impl ServicesMenu {
    #[must_use]
    pub fn card(&self, key: &IndicatorKey, config: &Config, clock: Clock) -> Option<HoverCard> {
        let row = NodeName::Named(key.name.clone());
        match key.group.family {
            IndicatorGroupFamily::LlamaServer => self.llama_server.card(config, clock, &row),
            IndicatorGroupFamily::CiRuns => self.ci_runs.card(config, clock, &row),
            IndicatorGroupFamily::ClaudeUsage => self.claude_usage.card(config, clock, &row),
            IndicatorGroupFamily::CopilotUsage => self.copilot_usage.card(config, clock, &row),
            IndicatorGroupFamily::OpenRouterCredit => {
                self.openrouter_credit.card(config, clock, &row)
            }
            IndicatorGroupFamily::SystemdManager => self.systemd_manager.card(config, clock, &row),
            IndicatorGroupFamily::SystemJournal => self.system_journal.card(config, clock, &row),
            IndicatorGroupFamily::UserJournal => self.user_journal.card(config, clock, &row),
            IndicatorGroupFamily::ClamavProtection => {
                self.clamav_protection.card(config, clock, &row)
            }
            IndicatorGroupFamily::PendingUpgrades => {
                self.pending_upgrades.card(config, clock, &row)
            }
            IndicatorGroupFamily::MessageBuses => self.message_buses.card(config, clock, &row),
            _ => None,
        }
    }
}

impl ServicesMenu {
    pub fn cascade_groups<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<CascadeGroup<'node, ServicesMenuMessage>> {
        iter::once(
            CascadeGroup {
                identity: self.llama_server.state.identity.clone(),
                header: self.llama_server.view(
                    config,
                    clock,
                    DrawPlacement::MenuHeader(layout),
                    (),
                    (),
                ),
                rows: self.llama_server.rows_view(config, clock, layout),
            }
            .map(ServicesMenuMessage::LlamaServer),
        )
        .chain(iter::once(
            CascadeGroup {
                identity: self.ci_runs.state.identity.clone(),
                header: self
                    .ci_runs
                    .view(config, clock, DrawPlacement::MenuHeader(layout), (), ()),
                rows: self.ci_runs.rows_view(config, clock, layout),
            }
            .map(ServicesMenuMessage::CiRuns),
        ))
        .chain(iter::once(
            CascadeGroup {
                identity: self.claude_usage.state.identity.clone(),
                header: self.claude_usage.view(
                    config,
                    clock,
                    DrawPlacement::MenuHeader(layout),
                    (),
                    (),
                ),
                rows: self.claude_usage.rows_view(config, clock, layout),
            }
            .map(ServicesMenuMessage::ClaudeUsage),
        ))
        .chain(iter::once(
            CascadeGroup {
                identity: self.copilot_usage.state.identity.clone(),
                header: self.copilot_usage.view(
                    config,
                    clock,
                    DrawPlacement::MenuHeader(layout),
                    (),
                    (),
                ),
                rows: self.copilot_usage.rows_view(config, clock, layout),
            }
            .map(ServicesMenuMessage::CopilotUsage),
        ))
        .chain(iter::once(
            CascadeGroup {
                identity: self.openrouter_credit.state.identity.clone(),
                header: self.openrouter_credit.view(
                    config,
                    clock,
                    DrawPlacement::MenuHeader(layout),
                    (),
                    (),
                ),
                rows: self.openrouter_credit.rows_view(config, clock, layout),
            }
            .map(ServicesMenuMessage::OpenRouterCredit),
        ))
        .chain(iter::once(
            CascadeGroup {
                identity: self.systemd_manager.state.identity.clone(),
                header: self.systemd_manager.view(
                    config,
                    clock,
                    DrawPlacement::MenuHeader(layout),
                    (),
                    (),
                ),
                rows: self.systemd_manager.rows_view(config, clock, layout),
            }
            .map(ServicesMenuMessage::SystemdManager),
        ))
        .chain(iter::once(
            CascadeGroup {
                identity: self.system_journal.state.identity.clone(),
                header: self.system_journal.view(
                    config,
                    clock,
                    DrawPlacement::MenuHeader(layout),
                    (),
                    (),
                ),
                rows: self.system_journal.rows_view(config, clock, layout),
            }
            .map(ServicesMenuMessage::SystemJournal),
        ))
        .chain(iter::once(
            CascadeGroup {
                identity: self.user_journal.state.identity.clone(),
                header: self.user_journal.view(
                    config,
                    clock,
                    DrawPlacement::MenuHeader(layout),
                    (),
                    (),
                ),
                rows: self.user_journal.rows_view(config, clock, layout),
            }
            .map(ServicesMenuMessage::UserJournal),
        ))
        .chain(
            (self.clamav_protection.presence() == Presence::Listed).then(|| {
                CascadeGroup {
                    identity: self.clamav_protection.state.identity.clone(),
                    header: self.clamav_protection.view(
                        config,
                        clock,
                        DrawPlacement::MenuHeader(layout),
                        (),
                        (),
                    ),
                    rows: self.clamav_protection.rows_view(config, clock, layout),
                }
                .map(ServicesMenuMessage::ClamavProtection)
            }),
        )
        .chain(iter::once(
            CascadeGroup {
                identity: self.pending_upgrades.state.identity.clone(),
                header: self.pending_upgrades.view(
                    config,
                    clock,
                    DrawPlacement::MenuHeader(layout),
                    (),
                    (),
                ),
                rows: self.pending_upgrades.rows_view(config, clock, layout),
            }
            .map(ServicesMenuMessage::PendingUpgrades),
        ))
        .chain(iter::once(
            CascadeGroup {
                identity: self.message_buses.state.identity.clone(),
                header: self.message_buses.view(
                    config,
                    clock,
                    DrawPlacement::MenuHeader(layout),
                    (),
                    (),
                ),
                rows: self.message_buses.rows_view(config, clock, layout),
            }
            .map(ServicesMenuMessage::MessageBuses),
        ))
        .collect()
    }
}
