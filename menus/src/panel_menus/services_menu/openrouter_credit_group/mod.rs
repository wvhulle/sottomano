use sottomano_surfaces::indicator_group_identity::{IndicatorGroupIdentity, NodeName};

use self::{best_models::BestModels, credit_spend::CreditSpend, strict_budget::StrictBudget};
use crate::{
    group_indicators::{
        indicator_drawing::NodeIcon,
        indicator_group_interaction::IndicatorGroupInteraction,
        panel_node::{ErasedIndicator, ErasedNode, IndicatorGroup, PanelNode},
    },
    panel_menus::services_menu::most_used_model::{MostUsedModel, MostUsedSpend},
};

mod best_models;
mod credit_spend;
mod most_used_model;
mod strict_budget;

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
        openrouter_credits::{OpenRouterAccount, OpenRouterSpend, OpenRouterStrictBudget},
        openrouter_model_rankings::{ModelRankingInputs, OpenRouterModelRankings},
    },
    system_protocol_clients::dbus_desktop_buses::{DesktopBuses, OnBus},
};
use sottomano_toml_config::{Config, secrets::StoredSecret};

use crate::group_indicators::subscribed_snapshot::SubscribedSnapshot;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpenRouterCreditSource {
    Spend,
    StrictBudget,
    ModelRankings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpenRouterCreditBusRequest {
    Refresh(OpenRouterCreditSource),
}

#[derive(Debug, Clone, Copy)]
pub enum OpenRouterCreditInteraction {
    OnBuses(OpenRouterCreditBusRequest),
}

pub struct OpenRouterCreditGroup {
    spend: SubscribedSnapshot<OpenRouterSpend>,
    strict_budget: SubscribedSnapshot<OpenRouterStrictBudget>,
    model_rankings: SubscribedSnapshot<OpenRouterModelRankings>,
    management_key: StoredSecret,
}

#[derive(Debug)]
pub enum OpenRouterCreditMessage {
    SoftBudget(SnapshotDelivery<OpenRouterSpend>),
    StrictBudget(SnapshotDelivery<OpenRouterStrictBudget>),
    ModelRankings(SnapshotDelivery<OpenRouterModelRankings>),
}

impl OpenRouterCreditGroup {
    #[must_use]
    pub fn new(management_key: StoredSecret) -> Self {
        Self {
            spend: SubscribedSnapshot::default(),
            strict_budget: SubscribedSnapshot::default(),
            model_rankings: SubscribedSnapshot::default(),
            management_key,
        }
    }

    pub fn on_buses(
        &self,
        request: OpenRouterCreditBusRequest,
        config: &Config,
        buses: &DesktopBuses,
    ) -> Task<OpenRouterCreditMessage> {
        let OpenRouterCreditBusRequest::Refresh(source) = request;
        let StoredSecret::Present(key) = self.management_key.clone() else {
            return Task::none();
        };
        match source {
            OpenRouterCreditSource::Spend => {
                first_delivery::<OpenRouterSpend>(account(key, config, buses))
                    .map(OpenRouterCreditMessage::SoftBudget)
            }
            OpenRouterCreditSource::StrictBudget => {
                first_delivery::<OpenRouterStrictBudget>(OnBus {
                    buses: buses.clone(),
                    inputs: key,
                })
                .map(OpenRouterCreditMessage::StrictBudget)
            }
            OpenRouterCreditSource::ModelRankings => {
                first_delivery::<OpenRouterModelRankings>(ranking_inputs(key, config, buses))
                    .map(OpenRouterCreditMessage::ModelRankings)
            }
        }
    }

    pub fn subscription(
        &self,
        config: &Config,
        buses: Option<&DesktopBuses>,
    ) -> Subscription<OpenRouterCreditMessage> {
        let Some(buses) = buses else {
            return Subscription::none();
        };
        let StoredSecret::Present(key) = self.management_key.clone() else {
            return Subscription::none();
        };
        Subscription::batch([
            snapshot_subscription::<OpenRouterSpend>(account(key.clone(), config, buses))
                .map(OpenRouterCreditMessage::SoftBudget),
            snapshot_subscription::<OpenRouterStrictBudget>(OnBus {
                buses: buses.clone(),
                inputs: key.clone(),
            })
            .map(OpenRouterCreditMessage::StrictBudget),
            snapshot_subscription::<OpenRouterModelRankings>(ranking_inputs(key, config, buses))
                .map(OpenRouterCreditMessage::ModelRankings),
        ])
    }

    pub fn update(
        &mut self,
        message: OpenRouterCreditMessage,
        clock: Clock,
    ) -> Task<OpenRouterCreditMessage> {
        match message {
            OpenRouterCreditMessage::SoftBudget(sample) => {
                self.spend.receive(sample, clock);
            }
            OpenRouterCreditMessage::StrictBudget(sample) => {
                self.strict_budget.receive(sample, clock);
            }
            OpenRouterCreditMessage::ModelRankings(sample) => {
                self.model_rankings.receive(sample, clock);
            }
        }
        Task::none()
    }

    pub fn interact(
        &mut self,
        interaction: OpenRouterCreditInteraction,
    ) -> Task<OpenRouterCreditMessage> {
        match interaction {
            OpenRouterCreditInteraction::OnBuses(_) => {}
        }
        Task::none()
    }
}

pub(super) fn credit_refresh_interaction(
    source: OpenRouterCreditSource,
) -> OpenRouterCreditInteraction {
    OpenRouterCreditInteraction::OnBuses(OpenRouterCreditBusRequest::Refresh(source))
}

fn account(
    management_key: PathBuf,
    config: &Config,
    buses: &DesktopBuses,
) -> OnBus<OpenRouterAccount> {
    let budget = &config.panel_menus.services.openrouter_credit;
    OnBus {
        buses: buses.clone(),
        inputs: OpenRouterAccount {
            management_key,
            budget: SpendBudget {
                monthly_limit_usd: budget.monthly_budget_usd,
            },
            daily_warning_usd: budget.daily_warning_usd,
        },
    }
}

fn ranking_inputs(
    management_key: PathBuf,
    config: &Config,
    buses: &DesktopBuses,
) -> OnBus<ModelRankingInputs> {
    OnBus {
        buses: buses.clone(),
        inputs: ModelRankingInputs {
            management_key,
            max_blended_per_million: config
                .panel_menus
                .services
                .openrouter_credit
                .max_blended_usd_per_million,
        },
    }
}

impl<'model> PanelNode<'model> for &'model OpenRouterCreditGroup {
    type Message = OpenRouterCreditMessage;
    type Interaction = OpenRouterCreditInteraction;
    type Child = ErasedNode<'model>;

    fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::OpenRouterCredit.title())
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(SimpleIcon::OpenRouter.into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<ErasedNode<'model>> {
        let group = *self;
        let refresh = IndicatorGroupInteraction::from(credit_refresh_interaction(
            OpenRouterCreditSource::Spend,
        ));
        [
            ErasedIndicator(CreditSpend { group }).into(),
            ErasedIndicator(StrictBudget { group }).into(),
            ErasedIndicator(BestModels { group }).into(),
        ]
        .into_iter()
        .chain(group.model_ranking().into_iter().flat_map(|ranking| {
            [
                ErasedIndicator(MostUsedModel {
                    ranking,
                    source: &group.spend,
                    refresh: refresh.clone(),
                })
                .into(),
                ErasedIndicator(MostUsedSpend {
                    ranking,
                    source: &group.spend,
                    refresh: refresh.clone(),
                })
                .into(),
            ]
        }))
        .collect()
    }
}

impl<'model> IndicatorGroup<'model> for &'model OpenRouterCreditGroup {
    type Headline = ErasedIndicator<CreditSpend<'model>>;

    fn identity(&self) -> IndicatorGroupIdentity {
        IndicatorGroupIdentity::sole(IndicatorGroupFamily::OpenRouterCredit)
    }

    fn headline(&self) -> ErasedIndicator<CreditSpend<'model>> {
        ErasedIndicator(CreditSpend { group: self })
    }
}
