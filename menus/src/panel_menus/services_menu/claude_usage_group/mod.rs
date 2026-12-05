mod ccusage_block_indicator;
mod ccusage_periods_indicator;
mod enterprise_spend_indicator;
mod most_used_model_indicator;
mod usage_windows_indicator;

use chrono::Locale;
use iced::{Subscription, Task};
use sottomano_surfaces::{
    background_runtime::{
        background_work::{first_delivery, snapshot_subscription},
        clock::Clock,
    },
    glyph_icons::{
        phosphor::{Phosphor, Weight},
        simple_icons::SimpleIcon,
    },
    hover_cards::hover_fetched_snapshot::HoverFetchedSnapshot,
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity},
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

use self::usage_windows_indicator::claude_usage_windows_indicator;
use crate::group_indicators::{
    group_indicator::GroupIndicator,
    indicator_group_content::{
        IndicatorGroupContent, IndicatorGroupExpansion, IndicatorGroupExpansionMessage,
        IndicatorListing,
    },
    panel_node::NodeAlerts,
    subscribed_snapshot::SubscribedSnapshot,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClaudeLocalSource {
    CcusagePeriods,
    CcusageBlock,
    CcusageModels,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClaudeUsageBusRequest {
    StartOrganizationFetch,
    RefreshUsageWindows,
    RefreshEnterpriseSpend,
}

#[derive(Debug, Clone, Copy)]
pub enum ClaudeUsageInteraction {
    Expansion(IndicatorGroupExpansionMessage),
    StopHoverFetches,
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
    organization: HoverFetchedSnapshot<ClaudeOrganization>,
    expansion: IndicatorGroupExpansion,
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
    pub fn collapse(&mut self) {
        self.expansion.collapse();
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
            organization: HoverFetchedSnapshot::default(),
            expansion: IndicatorGroupExpansion::default(),
        }
    }

    pub fn on_buses(
        &mut self,
        request: ClaudeUsageBusRequest,
        config: &Config,
        buses: &DesktopBuses,
        clock: Clock,
    ) -> Task<ClaudeUsageMessage> {
        let StoredSecret::Present(credentials) = self.oauth_credentials.clone() else {
            return Task::none();
        };
        match request {
            ClaudeUsageBusRequest::StartOrganizationFetch => self.organization.start_hover_fetch(
                OnBus {
                    buses: buses.clone(),
                    inputs: credentials,
                },
                ClaudeUsageMessage::OrganizationFetched,
                config,
                clock,
            ),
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
            ClaudeUsageInteraction::Expansion(expansion_message) => {
                self.expansion.update(expansion_message);
                Task::none()
            }
            ClaudeUsageInteraction::StopHoverFetches => {
                self.organization.stop();
                Task::none()
            }
            ClaudeUsageInteraction::Refresh(source) => self.refresh(source, config),
            ClaudeUsageInteraction::OnBuses(_) => Task::none(),
        }
    }
}

impl ClaudeUsageGroup {
    #[must_use]
    pub fn handle_alerts(&self, locale: Locale, clock: Clock) -> NodeAlerts {
        let windows_alert = self
            .usage_windows
            .get()
            .map(|windows| usage_windows_indicator::claude_usage_windows_alert(windows, clock));
        let enterprise_alert = self
            .enterprise_spend
            .get()
            .map(|spend| enterprise_spend_indicator::claude_enterprise_alert(spend, clock));
        let periods_alert = self
            .ccusage_periods
            .get()
            .map(|periods| ccusage_periods_indicator::claude_ccusage_periods_alert(periods, clock));
        windows_alert
            .into_iter()
            .chain(enterprise_alert)
            .chain(periods_alert)
            .map(|alert| {
                alert.node_alerts(
                    IndicatorGroupIdentity::sole(IndicatorGroupFamily::ClaudeUsage),
                    ClaudeUsageInteraction::Expansion(IndicatorGroupExpansionMessage::Expand),
                    locale,
                    clock,
                )
            })
            .collect()
    }

    pub fn group_content(&self, clock: Clock) -> IndicatorGroupContent<'_> {
        let headline_indicator = self.usage_windows_headline(clock);
        IndicatorGroupContent::expandable(
            IndicatorGroupFamily::ClaudeUsage,
            headline_indicator,
            &self.expansion,
            ClaudeUsageInteraction::Expansion,
            move || {
                [
                    self.usage_windows_listing(clock),
                    self.enterprise_spend_listing(clock),
                    self.ccusage_periods_listing(clock),
                    self.ccusage_block_listing(),
                    IndicatorListing::Listed(self.most_used_model_rows()),
                ]
                .into_iter()
                .collect()
            },
        )
    }

    fn usage_windows_headline(&self, clock: Clock) -> GroupIndicator<'_> {
        self.usage_windows_indicator(self.usage_windows.indicator(
            |held_snapshot| claude_usage_windows_indicator(held_snapshot, clock),
            Phosphor::Gauge(Weight::Regular).into(),
        ))
        .with_headline_glyph(SimpleIcon::Claude.into())
    }
}
