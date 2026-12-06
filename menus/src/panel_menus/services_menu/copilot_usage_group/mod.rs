use sottomano_surfaces::indicator_group_identity::{IndicatorGroupIdentity, NodeName};

use self::{
    cli_spend::CopilotCliSpend, free_quota::CopilotFreeQuota, metered_quota::CopilotMeteredQuota,
};
use crate::{
    group_indicators::{
        indicator_drawing::NodeIcon,
        indicator_group_interaction::IndicatorGroupInteraction,
        panel_node::{ErasedIndicator, ErasedNode, IndicatorGroup, PanelNode},
    },
    panel_menus::services_menu::most_used_model::{MostUsedModel, MostUsedSpend},
};

mod cli_spend;
mod free_quota;
mod metered_quota;
mod most_used_model;

use std::path::PathBuf;

use iced::{Subscription, Task};
use sottomano_surfaces::{
    background_runtime::{
        background_work::{first_delivery, snapshot_subscription},
        clock::Clock,
    },
    glyph_icons::simple_icons::SimpleIcon,
    indicator_group_identity::IndicatorGroupFamily,
};
use sottomano_system_readings::{
    SnapshotDelivery,
    ai_usage_spend::{
        calendar_spend_forecast::SpendBudget,
        copilot_usage::{CopilotCcusage, CopilotFree, CopilotMetered},
    },
    system_protocol_clients::dbus_desktop_buses::{DesktopBuses, OnBus},
};
use sottomano_toml_config::{Config, secrets::StoredSecret};

use crate::group_indicators::subscribed_snapshot::SubscribedSnapshot;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CopilotAccountSource {
    Metered,
    Free,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CopilotUsageBusRequest {
    Refresh(CopilotAccountSource),
}

#[derive(Debug, Clone, Copy)]
pub enum CopilotUsageInteraction {
    RefreshCli,
    OnBuses(CopilotUsageBusRequest),
}

pub struct CopilotUsageGroup {
    metered: SubscribedSnapshot<CopilotMetered>,
    free: SubscribedSnapshot<CopilotFree>,
    cli: SubscribedSnapshot<CopilotCcusage>,
    gh_auth_token: StoredSecret,
}

#[derive(Debug)]
pub enum CopilotUsageMessage {
    Metered(SnapshotDelivery<CopilotMetered>),
    Free(SnapshotDelivery<CopilotFree>),
    Cli(SnapshotDelivery<CopilotCcusage>),
}

impl CopilotUsageGroup {
    #[must_use]
    pub fn new(gh_auth_token: StoredSecret) -> Self {
        Self {
            metered: SubscribedSnapshot::default(),
            free: SubscribedSnapshot::default(),
            cli: SubscribedSnapshot::default(),
            gh_auth_token,
        }
    }

    fn account(&self, buses: &DesktopBuses) -> Option<OnBus<PathBuf>> {
        let StoredSecret::Present(gh_auth_token) = &self.gh_auth_token else {
            return None;
        };
        Some(OnBus {
            buses: buses.clone(),
            inputs: gh_auth_token.clone(),
        })
    }

    pub fn on_buses(
        &self,
        request: CopilotUsageBusRequest,
        buses: &DesktopBuses,
    ) -> Task<CopilotUsageMessage> {
        let CopilotUsageBusRequest::Refresh(source) = request;
        let Some(account) = self.account(buses) else {
            return Task::none();
        };
        match source {
            CopilotAccountSource::Metered => {
                first_delivery::<CopilotMetered>(account).map(CopilotUsageMessage::Metered)
            }
            CopilotAccountSource::Free => {
                first_delivery::<CopilotFree>(account).map(CopilotUsageMessage::Free)
            }
        }
    }

    pub fn subscription(config: &Config) -> Subscription<CopilotUsageMessage> {
        snapshot_subscription::<CopilotCcusage>(cli_budget(config)).map(CopilotUsageMessage::Cli)
    }

    pub fn account_subscription(&self, buses: &DesktopBuses) -> Subscription<CopilotUsageMessage> {
        Subscription::batch(self.account(buses).into_iter().flat_map(|account| {
            [
                snapshot_subscription::<CopilotMetered>(account.clone())
                    .map(CopilotUsageMessage::Metered),
                snapshot_subscription::<CopilotFree>(account).map(CopilotUsageMessage::Free),
            ]
        }))
    }

    pub fn update(
        &mut self,
        message: CopilotUsageMessage,
        clock: Clock,
    ) -> Task<CopilotUsageMessage> {
        match message {
            CopilotUsageMessage::Metered(sample) => self.metered.receive(sample, clock),
            CopilotUsageMessage::Free(sample) => self.free.receive(sample, clock),
            CopilotUsageMessage::Cli(sample) => self.cli.receive(sample, clock),
        }
        Task::none()
    }

    pub fn interact(
        &mut self,
        interaction: CopilotUsageInteraction,
        config: &Config,
    ) -> Task<CopilotUsageMessage> {
        match interaction {
            CopilotUsageInteraction::RefreshCli => {
                first_delivery::<CopilotCcusage>(cli_budget(config)).map(CopilotUsageMessage::Cli)
            }
            CopilotUsageInteraction::OnBuses(_) => Task::none(),
        }
    }
}

fn cli_budget(config: &Config) -> SpendBudget {
    SpendBudget {
        monthly_limit_usd: config.panel_menus.services.copilot_usage.monthly_budget_usd,
    }
}

impl<'model> PanelNode<'model> for &'model CopilotUsageGroup {
    type Message = CopilotUsageMessage;
    type Interaction = CopilotUsageInteraction;
    type Child = ErasedNode<'model>;

    fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::CopilotUsage.title())
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(SimpleIcon::GitHubCopilot.into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<ErasedNode<'model>> {
        let group = *self;
        let refresh = IndicatorGroupInteraction::from(CopilotUsageInteraction::RefreshCli);
        [
            ErasedIndicator(CopilotMeteredQuota { group }).into(),
            ErasedIndicator(CopilotFreeQuota { group }).into(),
            ErasedIndicator(CopilotCliSpend { group }).into(),
        ]
        .into_iter()
        .chain(group.model_ranking().into_iter().flat_map(|ranking| {
            [
                ErasedIndicator(MostUsedModel {
                    ranking,
                    source: &group.cli,
                    refresh: refresh.clone(),
                })
                .into(),
                ErasedIndicator(MostUsedSpend {
                    ranking,
                    source: &group.cli,
                    refresh: refresh.clone(),
                })
                .into(),
            ]
        }))
        .collect()
    }
}

impl<'model> IndicatorGroup<'model> for &'model CopilotUsageGroup {
    type Headline = ErasedIndicator<CopilotMeteredQuota<'model>>;

    fn identity(&self) -> IndicatorGroupIdentity {
        IndicatorGroupIdentity::sole(IndicatorGroupFamily::CopilotUsage)
    }

    fn headline(&self) -> ErasedIndicator<CopilotMeteredQuota<'model>> {
        ErasedIndicator(CopilotMeteredQuota { group: self })
    }
}
