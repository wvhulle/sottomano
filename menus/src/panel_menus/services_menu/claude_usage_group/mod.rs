use sottomano_surfaces::indicator_group_identity::{IndicatorGroupIdentity, NodeName};

use self::{
    ccusage_block::ClaudeCcusageBlockNode, ccusage_periods::ClaudeCcusagePeriodsNode,
    enterprise_spend::ClaudeEnterpriseSpendNode, usage_windows::ClaudeUsageWindowsNode,
};
use crate::{
    group_indicators::{
        indicator_drawing::NodeIcon,
        indicator_group_interaction::IndicatorGroupInteraction,
        panel_node::{ErasedIndicator, ErasedNode, IndicatorGroup, PanelNode},
    },
    panel_menus::services_menu::most_used_model::{MostUsedModel, MostUsedSpend},
};
mod ccusage_block;
mod ccusage_periods;
mod enterprise_spend;
mod most_used_model;
mod usage_windows;

use iced::{Subscription, Task};
use sottomano_surfaces::{
    background_runtime::{
        background_work::{first_delivery, own_bus_snapshot_subscription, snapshot_subscription},
        clock::Clock,
    },
    glyph_icons::simple_icons::SimpleIcon,
    indicator_group_identity::IndicatorGroupFamily,
};
use sottomano_system_readings::{
    SnapshotDelivery,
    ai_usage_spend::{
        calendar_spend_forecast::SpendBudget,
        claude_usage::{
            ClaudeCcusageBlock, ClaudeCcusageModels, ClaudeCcusagePeriods, ClaudeEnterpriseSpend,
            ClaudeLocalLogs, ClaudeOrganization, ClaudeUsageWindows,
        },
    },
    system_protocol_clients::dbus_desktop_buses::{DesktopBuses, OnBus},
};
use sottomano_toml_config::{Config, secrets::StoredSecret};

use crate::{
    group_indicators::subscribed_snapshot::SubscribedSnapshot,
    panel_menus::menu_routing::PanelMenusMessage,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClaudeLocalSource {
    CcusagePeriods,
    CcusageBlock,
    CcusageModels,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClaudeUsageBusRequest {
    RefreshUsageWindows,
    RefreshEnterpriseSpend,
}

#[derive(Debug, Clone, Copy)]
pub enum ClaudeUsageInteraction {
    Refresh(ClaudeLocalSource),
    OnBuses(ClaudeUsageBusRequest),
}

pub struct ClaudeUsageGroup {
    usage_windows: SubscribedSnapshot<ClaudeUsageWindows>,
    enterprise_spend: SubscribedSnapshot<ClaudeEnterpriseSpend>,
    ccusage_periods: SubscribedSnapshot<ClaudeCcusagePeriods>,
    ccusage_block: SubscribedSnapshot<ClaudeCcusageBlock>,
    ccusage_models: SubscribedSnapshot<ClaudeCcusageModels>,
    oauth_credentials: StoredSecret,
    organization: SubscribedSnapshot<ClaudeOrganization>,
}

#[derive(Debug)]
pub enum ClaudeUsageMessage {
    UsageWindows(Box<SnapshotDelivery<ClaudeUsageWindows>>),
    EnterpriseSpend(SnapshotDelivery<ClaudeEnterpriseSpend>),
    OrganizationFetched(SnapshotDelivery<ClaudeOrganization>),
    CcusagePeriods(SnapshotDelivery<ClaudeCcusagePeriods>),
    CcusageBlock(SnapshotDelivery<ClaudeCcusageBlock>),
    CcusageModels(SnapshotDelivery<ClaudeCcusageModels>),
}

impl ClaudeUsageGroup {
    fn organization_card_sources(&self) -> Subscription<PanelMenusMessage> {
        let StoredSecret::Present(credentials) = self.oauth_credentials.clone() else {
            return Subscription::none();
        };
        own_bus_snapshot_subscription::<ClaudeOrganization, _>(credentials, |buses, inputs| OnBus {
            buses,
            inputs,
        })
        .map(ClaudeUsageMessage::OrganizationFetched)
        .map(PanelMenusMessage::from)
    }

    #[must_use]
    pub fn new(oauth_credentials: StoredSecret) -> Self {
        Self {
            usage_windows: SubscribedSnapshot::default(),
            enterprise_spend: SubscribedSnapshot::default(),
            ccusage_periods: SubscribedSnapshot::default(),
            ccusage_block: SubscribedSnapshot::default(),
            ccusage_models: SubscribedSnapshot::default(),
            oauth_credentials,
            organization: SubscribedSnapshot::default(),
        }
    }

    pub fn on_buses(
        &mut self,
        request: ClaudeUsageBusRequest,
        buses: &DesktopBuses,
    ) -> Task<ClaudeUsageMessage> {
        let StoredSecret::Present(credentials) = self.oauth_credentials.clone() else {
            return Task::none();
        };
        match request {
            ClaudeUsageBusRequest::RefreshUsageWindows => {
                first_delivery::<ClaudeUsageWindows>(OnBus {
                    buses: buses.clone(),
                    inputs: credentials,
                })
                .map(|sample| ClaudeUsageMessage::UsageWindows(Box::new(sample)))
            }
            ClaudeUsageBusRequest::RefreshEnterpriseSpend => {
                first_delivery::<ClaudeEnterpriseSpend>(OnBus {
                    buses: buses.clone(),
                    inputs: credentials,
                })
                .map(ClaudeUsageMessage::EnterpriseSpend)
            }
        }
    }

    fn local_logs(&self, config: &Config) -> ClaudeLocalLogs {
        ClaudeLocalLogs {
            budget: SpendBudget {
                monthly_limit_usd: config.panel_menus.services.claude_usage.monthly_budget_usd,
            },
            credentials: self.oauth_credentials.clone(),
        }
    }

    fn refresh(&self, source: ClaudeLocalSource, config: &Config) -> Task<ClaudeUsageMessage> {
        match source {
            ClaudeLocalSource::CcusagePeriods => {
                first_delivery::<ClaudeCcusagePeriods>(self.local_logs(config))
                    .map(ClaudeUsageMessage::CcusagePeriods)
            }
            ClaudeLocalSource::CcusageModels => {
                first_delivery::<ClaudeCcusageModels>(self.oauth_credentials.clone())
                    .map(ClaudeUsageMessage::CcusageModels)
            }
            ClaudeLocalSource::CcusageBlock => {
                first_delivery::<ClaudeCcusageBlock>(self.local_logs(config))
                    .map(ClaudeUsageMessage::CcusageBlock)
            }
        }
    }

    pub fn subscription(
        &self,
        config: &Config,
        buses: Option<&DesktopBuses>,
    ) -> Subscription<ClaudeUsageMessage> {
        let local_logs = self.local_logs(config);
        let mut subscriptions = vec![
            snapshot_subscription::<ClaudeCcusageBlock>(local_logs.clone())
                .map(ClaudeUsageMessage::CcusageBlock),
            snapshot_subscription::<ClaudeCcusagePeriods>(local_logs)
                .map(ClaudeUsageMessage::CcusagePeriods),
            snapshot_subscription::<ClaudeCcusageModels>(self.oauth_credentials.clone())
                .map(ClaudeUsageMessage::CcusageModels),
        ];
        if let StoredSecret::Present(key) = &self.oauth_credentials
            && let Some(buses) = buses
        {
            subscriptions.extend([
                snapshot_subscription::<ClaudeUsageWindows>(OnBus {
                    buses: buses.clone(),
                    inputs: key.clone(),
                })
                .map(|sample| ClaudeUsageMessage::UsageWindows(Box::new(sample))),
                snapshot_subscription::<ClaudeEnterpriseSpend>(OnBus {
                    buses: buses.clone(),
                    inputs: key.clone(),
                })
                .map(ClaudeUsageMessage::EnterpriseSpend),
            ]);
        }
        Subscription::batch(subscriptions)
    }

    pub fn update(
        &mut self,
        message: ClaudeUsageMessage,
        clock: Clock,
    ) -> Task<ClaudeUsageMessage> {
        match message {
            ClaudeUsageMessage::UsageWindows(sample) => {
                self.usage_windows.receive(*sample, clock);
            }
            ClaudeUsageMessage::EnterpriseSpend(sample) => {
                self.enterprise_spend.receive(sample, clock);
            }
            ClaudeUsageMessage::OrganizationFetched(fetched) => {
                self.organization.receive(fetched, clock);
            }
            ClaudeUsageMessage::CcusagePeriods(sample) => {
                self.ccusage_periods.receive(sample, clock);
            }
            ClaudeUsageMessage::CcusageBlock(sample) => {
                self.ccusage_block.receive(sample, clock);
            }
            ClaudeUsageMessage::CcusageModels(sample) => {
                self.ccusage_models.receive(sample, clock);
            }
        }
        Task::none()
    }

    pub fn interact(
        &mut self,
        interaction: ClaudeUsageInteraction,
        config: &Config,
    ) -> Task<ClaudeUsageMessage> {
        match interaction {
            ClaudeUsageInteraction::Refresh(source) => self.refresh(source, config),
            ClaudeUsageInteraction::OnBuses(_) => Task::none(),
        }
    }
}

impl ClaudeUsageGroup {}

impl<'model> PanelNode<'model> for &'model ClaudeUsageGroup {
    type Message = ClaudeUsageMessage;
    type Interaction = ClaudeUsageInteraction;
    type Child = ErasedNode<'model>;

    fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::ClaudeUsage.title())
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(SimpleIcon::Claude.into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<ErasedNode<'model>> {
        let group = *self;
        let refresh = IndicatorGroupInteraction::from(ClaudeUsageInteraction::Refresh(
            ClaudeLocalSource::CcusageModels,
        ));
        let model = group.model_ranking().map(|ranking| {
            ErasedIndicator(MostUsedModel {
                ranking,
                source: &group.ccusage_models,
                refresh: refresh.clone(),
            })
            .into()
        });
        let billed = group.billed_model_ranking().map(|ranking| {
            ErasedIndicator(MostUsedSpend {
                ranking,
                source: &group.ccusage_models,
                refresh: refresh.clone(),
            })
            .into()
        });
        [
            ErasedIndicator(ClaudeUsageWindowsNode { group }).into(),
            ErasedIndicator(ClaudeEnterpriseSpendNode { group }).into(),
            ErasedIndicator(ClaudeCcusagePeriodsNode { group }).into(),
            ErasedIndicator(ClaudeCcusageBlockNode { group }).into(),
        ]
        .into_iter()
        .chain(model)
        .chain(billed)
        .collect()
    }
}

impl<'model> IndicatorGroup<'model> for &'model ClaudeUsageGroup {
    type Headline = ErasedIndicator<ClaudeUsageWindowsNode<'model>>;

    fn identity(&self) -> IndicatorGroupIdentity {
        IndicatorGroupIdentity::sole(IndicatorGroupFamily::ClaudeUsage)
    }

    fn headline(&self) -> ErasedIndicator<ClaudeUsageWindowsNode<'model>> {
        ErasedIndicator(ClaudeUsageWindowsNode { group: self })
    }
}
