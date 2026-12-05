use iced::Subscription;
use sottomano_surfaces::background_runtime::clock::Clock;
use sottomano_system_readings::system_protocol_clients::dbus_desktop_buses::DesktopBuses;
use sottomano_toml_config::Config;

use super::{
    ServicesMenu,
    ci_runs_group::{CiRunsInteraction, CiRunsMessage},
    claude_usage_group::{ClaudeUsageBusRequest, ClaudeUsageInteraction, ClaudeUsageMessage},
    copilot_usage_group::{
        CopilotUsageBusRequest, CopilotUsageGroup, CopilotUsageInteraction, CopilotUsageMessage,
    },
    journal_events_group::{JournalEventsGroup, JournalEventsInteraction, JournalEventsMessage},
    llama_server_group::{LlamaServerInteraction, LlamaServerMessage},
    openrouter_credit_group::{
        OpenRouterCreditBusRequest, OpenRouterCreditInteraction, OpenRouterCreditMessage,
    },
    pending_upgrades_group::{
        PendingUpgradesGroup, PendingUpgradesInteraction, PendingUpgradesMessage,
    },
    systemd_manager_group::{
        SystemdManagerGroup, SystemdManagerInteraction, SystemdManagerMessage,
    },
};
use crate::{
    group_indicators::indicator_group_interaction::IndicatorGroupInteraction,
    panel_menus::{
        menu_routing::{PanelMenusInteraction, PanelMenusMessage},
        menu_update::MenuUpdate,
    },
};

#[derive(Debug)]
pub enum ServicesMenuMessage {
    SystemdManager(SystemdManagerMessage),
    JournalEvents(JournalEventsMessage),
    PendingUpgrades(PendingUpgradesMessage),
    ClaudeUsage(ClaudeUsageMessage),
    CopilotUsage(CopilotUsageMessage),
    OpenRouterCredit(OpenRouterCreditMessage),
    LlamaServer(LlamaServerMessage),
    CiRuns(CiRunsMessage),
}

#[derive(Debug, Clone)]
pub enum ServicesMenuInteraction {
    SystemdManager(SystemdManagerInteraction),
    JournalEvents(JournalEventsInteraction),
    PendingUpgrades(PendingUpgradesInteraction),
    ClaudeUsage(ClaudeUsageInteraction),
    CopilotUsage(CopilotUsageInteraction),
    OpenRouterCredit(OpenRouterCreditInteraction),
    LlamaServer(LlamaServerInteraction),
    CiRuns(CiRunsInteraction),
}

impl ServicesMenu {
    pub fn update(
        &mut self,
        message: ServicesMenuMessage,
        clock: Clock,
        config: &Config,
    ) -> MenuUpdate<ServicesMenuMessage> {
        match message {
            ServicesMenuMessage::SystemdManager(delivery) => {
                MenuUpdate::from(self.systemd_manager_group.update(delivery, clock))
                    .map(ServicesMenuMessage::SystemdManager)
            }
            ServicesMenuMessage::JournalEvents(delivery) => {
                MenuUpdate::from(self.journal_events_group.update(delivery, clock))
                    .map(ServicesMenuMessage::JournalEvents)
            }
            ServicesMenuMessage::PendingUpgrades(delivery) => {
                MenuUpdate::from(self.pending_upgrades_group.update(delivery, clock))
                    .map(ServicesMenuMessage::PendingUpgrades)
            }
            ServicesMenuMessage::ClaudeUsage(delivery) => {
                MenuUpdate::from(self.claude_usage_group.update(delivery, clock))
                    .map(ServicesMenuMessage::ClaudeUsage)
            }
            ServicesMenuMessage::CopilotUsage(delivery) => {
                MenuUpdate::from(self.copilot_usage_group.update(delivery, clock))
                    .map(ServicesMenuMessage::CopilotUsage)
            }
            ServicesMenuMessage::OpenRouterCredit(delivery) => {
                MenuUpdate::from(self.openrouter_credit_group.update(delivery, clock))
                    .map(ServicesMenuMessage::OpenRouterCredit)
            }
            ServicesMenuMessage::LlamaServer(delivery) => {
                MenuUpdate::from(self.llama_server_group.update(delivery, config, clock))
                    .map(ServicesMenuMessage::LlamaServer)
            }
            ServicesMenuMessage::CiRuns(delivery) => {
                MenuUpdate::from(self.ci_runs_group.update(delivery, clock))
                    .map(ServicesMenuMessage::CiRuns)
            }
        }
    }

    pub fn interact(
        &mut self,
        interaction: ServicesMenuInteraction,
        config: &Config,
        clock: Clock,
    ) -> MenuUpdate<ServicesMenuMessage> {
        match interaction {
            ServicesMenuInteraction::SystemdManager(interaction) => {
                MenuUpdate::from(self.systemd_manager_group.interact(interaction))
                    .map(ServicesMenuMessage::SystemdManager)
            }
            ServicesMenuInteraction::JournalEvents(interaction) => {
                MenuUpdate::from(JournalEventsGroup::interact(interaction))
                    .map(ServicesMenuMessage::JournalEvents)
            }
            ServicesMenuInteraction::PendingUpgrades(interaction) => {
                MenuUpdate::from(self.pending_upgrades_group.interact(interaction))
                    .map(ServicesMenuMessage::PendingUpgrades)
            }
            ServicesMenuInteraction::ClaudeUsage(interaction) => {
                MenuUpdate::from(self.claude_usage_group.interact(interaction, config))
                    .map(ServicesMenuMessage::ClaudeUsage)
            }
            ServicesMenuInteraction::CopilotUsage(interaction) => {
                MenuUpdate::from(self.copilot_usage_group.interact(interaction, config))
                    .map(ServicesMenuMessage::CopilotUsage)
            }
            ServicesMenuInteraction::OpenRouterCredit(interaction) => {
                MenuUpdate::from(self.openrouter_credit_group.interact(interaction))
                    .map(ServicesMenuMessage::OpenRouterCredit)
            }
            ServicesMenuInteraction::LlamaServer(interaction) => {
                MenuUpdate::from(self.llama_server_group.interact(interaction, config, clock))
                    .map(ServicesMenuMessage::LlamaServer)
            }
            ServicesMenuInteraction::CiRuns(interaction) => {
                MenuUpdate::from(self.ci_runs_group.interact(interaction))
                    .map(ServicesMenuMessage::CiRuns)
            }
        }
    }

    pub fn subscription(
        &self,
        buses: Option<&DesktopBuses>,
        config: &Config,
    ) -> Subscription<ServicesMenuMessage> {
        Subscription::batch([
            JournalEventsGroup::subscription().map(ServicesMenuMessage::JournalEvents),
            self.claude_usage_group
                .subscription(config, buses)
                .map(ServicesMenuMessage::ClaudeUsage),
            CopilotUsageGroup::subscription(config).map(ServicesMenuMessage::CopilotUsage),
            self.openrouter_credit_group
                .subscription(config, buses)
                .map(ServicesMenuMessage::OpenRouterCredit),
        ])
    }

    pub fn bus_subscription(
        &self,
        buses: &DesktopBuses,
        config: &Config,
    ) -> Subscription<ServicesMenuMessage> {
        Subscription::batch([
            SystemdManagerGroup::subscription(&config.panel_menus.services.systemd_manager, buses)
                .map(ServicesMenuMessage::SystemdManager),
            PendingUpgradesGroup::subscription(buses).map(ServicesMenuMessage::PendingUpgrades),
            self.ci_runs_group
                .subscription(buses)
                .map(ServicesMenuMessage::CiRuns),
            self.copilot_usage_group
                .account_subscription(buses)
                .map(ServicesMenuMessage::CopilotUsage),
            self.llama_server_group
                .subscription(buses)
                .map(ServicesMenuMessage::LlamaServer),
        ])
    }
}

#[derive(Debug, Clone, Copy)]
pub enum ServicesMenuBusRequest {
    ClaudeUsage(ClaudeUsageBusRequest),
    CopilotUsage(CopilotUsageBusRequest),
    OpenRouterCredit(OpenRouterCreditBusRequest),
}

impl TryFrom<ServicesMenuInteraction> for ServicesMenuBusRequest {
    type Error = ServicesMenuInteraction;

    fn try_from(interaction: ServicesMenuInteraction) -> Result<Self, Self::Error> {
        match interaction {
            ServicesMenuInteraction::ClaudeUsage(ClaudeUsageInteraction::OnBuses(request)) => {
                Ok(Self::ClaudeUsage(request))
            }
            ServicesMenuInteraction::CopilotUsage(CopilotUsageInteraction::OnBuses(request)) => {
                Ok(Self::CopilotUsage(request))
            }
            ServicesMenuInteraction::OpenRouterCredit(OpenRouterCreditInteraction::OnBuses(
                request,
            )) => Ok(Self::OpenRouterCredit(request)),
            local => Err(local),
        }
    }
}

impl ServicesMenu {
    pub fn on_buses(
        &mut self,
        request: ServicesMenuBusRequest,
        buses: &DesktopBuses,
        config: &Config,
        clock: Clock,
    ) -> MenuUpdate<ServicesMenuMessage> {
        match request {
            ServicesMenuBusRequest::ClaudeUsage(request) => MenuUpdate::from(
                self.claude_usage_group
                    .on_buses(request, config, buses, clock),
            )
            .map(ServicesMenuMessage::ClaudeUsage),
            ServicesMenuBusRequest::CopilotUsage(request) => {
                MenuUpdate::from(self.copilot_usage_group.on_buses(request, buses))
                    .map(ServicesMenuMessage::CopilotUsage)
            }
            ServicesMenuBusRequest::OpenRouterCredit(request) => MenuUpdate::from(
                self.openrouter_credit_group
                    .on_buses(request, config, buses),
            )
            .map(ServicesMenuMessage::OpenRouterCredit),
        }
    }
}

impl From<ServicesMenuInteraction> for IndicatorGroupInteraction {
    fn from(interaction: ServicesMenuInteraction) -> Self {
        IndicatorGroupInteraction::from(PanelMenusInteraction::Services(interaction))
    }
}

impl From<SystemdManagerInteraction> for IndicatorGroupInteraction {
    fn from(interaction: SystemdManagerInteraction) -> Self {
        IndicatorGroupInteraction::from(ServicesMenuInteraction::SystemdManager(interaction))
    }
}

impl From<JournalEventsInteraction> for IndicatorGroupInteraction {
    fn from(interaction: JournalEventsInteraction) -> Self {
        IndicatorGroupInteraction::from(ServicesMenuInteraction::JournalEvents(interaction))
    }
}

impl From<PendingUpgradesInteraction> for IndicatorGroupInteraction {
    fn from(interaction: PendingUpgradesInteraction) -> Self {
        IndicatorGroupInteraction::from(ServicesMenuInteraction::PendingUpgrades(interaction))
    }
}

impl From<ClaudeUsageInteraction> for IndicatorGroupInteraction {
    fn from(interaction: ClaudeUsageInteraction) -> Self {
        IndicatorGroupInteraction::from(ServicesMenuInteraction::ClaudeUsage(interaction))
    }
}

impl From<CopilotUsageInteraction> for IndicatorGroupInteraction {
    fn from(interaction: CopilotUsageInteraction) -> Self {
        IndicatorGroupInteraction::from(ServicesMenuInteraction::CopilotUsage(interaction))
    }
}

impl From<OpenRouterCreditInteraction> for IndicatorGroupInteraction {
    fn from(interaction: OpenRouterCreditInteraction) -> Self {
        IndicatorGroupInteraction::from(ServicesMenuInteraction::OpenRouterCredit(interaction))
    }
}

impl From<LlamaServerInteraction> for IndicatorGroupInteraction {
    fn from(interaction: LlamaServerInteraction) -> Self {
        IndicatorGroupInteraction::from(ServicesMenuInteraction::LlamaServer(interaction))
    }
}

impl From<CiRunsInteraction> for IndicatorGroupInteraction {
    fn from(interaction: CiRunsInteraction) -> Self {
        IndicatorGroupInteraction::from(ServicesMenuInteraction::CiRuns(interaction))
    }
}

impl From<SystemdManagerMessage> for PanelMenusMessage {
    fn from(message: SystemdManagerMessage) -> Self {
        PanelMenusMessage::Services(ServicesMenuMessage::SystemdManager(message))
    }
}

impl From<JournalEventsMessage> for PanelMenusMessage {
    fn from(message: JournalEventsMessage) -> Self {
        PanelMenusMessage::Services(ServicesMenuMessage::JournalEvents(message))
    }
}

impl From<PendingUpgradesMessage> for PanelMenusMessage {
    fn from(message: PendingUpgradesMessage) -> Self {
        PanelMenusMessage::Services(ServicesMenuMessage::PendingUpgrades(message))
    }
}

impl From<ClaudeUsageMessage> for PanelMenusMessage {
    fn from(message: ClaudeUsageMessage) -> Self {
        PanelMenusMessage::Services(ServicesMenuMessage::ClaudeUsage(message))
    }
}

impl From<CopilotUsageMessage> for PanelMenusMessage {
    fn from(message: CopilotUsageMessage) -> Self {
        PanelMenusMessage::Services(ServicesMenuMessage::CopilotUsage(message))
    }
}

impl From<OpenRouterCreditMessage> for PanelMenusMessage {
    fn from(message: OpenRouterCreditMessage) -> Self {
        PanelMenusMessage::Services(ServicesMenuMessage::OpenRouterCredit(message))
    }
}

impl From<LlamaServerMessage> for PanelMenusMessage {
    fn from(message: LlamaServerMessage) -> Self {
        PanelMenusMessage::Services(ServicesMenuMessage::LlamaServer(message))
    }
}

impl From<CiRunsMessage> for PanelMenusMessage {
    fn from(message: CiRunsMessage) -> Self {
        PanelMenusMessage::Services(ServicesMenuMessage::CiRuns(message))
    }
}
