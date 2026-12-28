use std::{
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{
    popovers::{MenuItem, MenuRowLayout},
    theming::text_color,
};
use iced::{Element, Subscription};
use sottomano_panel_nodes::group_indicators::node_tree::{
    BusLink, CardOffer, ChildNodes, DrawPlacement, GroupHeadline, GroupState, IndicatorNode,
    KeyedChildEvent, Liveness, NodeAction, NodeGestures, NodeStateMessage, Presence,
    panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    glyph_icons::{icon_glyph::IconGlyph, simple_icons::SimpleIcon},
    hover_cards::{
        hover_card_body::{Section, SectionBody, shown_hover_card::AlertWatch},
        latest_source_value::LatestSourceValue,
    },
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupKey, NodeName},
    indicator_keys::openrouter_credit_indicators::OpenRouterCreditKey,
};
use sottomano_system_readings::{
    Source,
    ai_usage_spend::{
        calendar_spend_forecast::SpendBudget,
        openrouter_credits::{
            OpenRouterAccount, OpenRouterSpend, OpenRouterSpendSource, OpenRouterStrictBudget,
            OpenRouterStrictBudgetSource,
        },
        openrouter_model_rankings::{OpenRouterModelRankings, OpenRouterModelRankingsSource},
    },
    system_protocol_clients::dbus_desktop_buses::SystemBus,
};
use sottomano_toml_config::{Config, secrets::StoredSecret};

use self::{
    best_models::BestModels,
    credit_spend::{CreditSpend, spend_panel_visibility},
    strict_budget::StrictBudget,
};
use crate::services_menu::{
    model_spend_ranking_table::{ModelSpendRanking, RankedSpan},
    most_used_model::{MostUsedModel, MostUsedSpend},
};

mod best_models;
mod credit_spend;
mod strict_budget;

#[derive(Debug, Clone)]
pub enum OpenRouterIndicatorMessage {
    StrictBudget(
        Result<OpenRouterStrictBudget, <OpenRouterStrictBudgetSource as Source>::SourceError>,
    ),
    BestModels(
        Result<OpenRouterModelRankings, <OpenRouterModelRankingsSource as Source>::SourceError>,
    ),
}

#[derive(Debug, Clone)]
pub enum OpenRouterCreditMessage {
    Spend(Result<OpenRouterSpend, <OpenRouterSpendSource as Source>::SourceError>),
    Indicator(KeyedChildEvent<OpenRouterCreditKey, OpenRouterIndicatorMessage>),
    State(NodeStateMessage),
}

#[derive(Clone, Copy)]
pub struct OpenRouterCreditInput<'parent> {
    pub spend: &'parent LatestSourceValue<OpenRouterSpendSource>,
    pub management_key: &'parent StoredSecret,
    pub system_bus: &'parent BusLink<SystemBus>,
    pub group_state: &'parent GroupState,
}

pub struct OpenRouterCreditGroup {
    pub spend: LatestSourceValue<OpenRouterSpendSource>,
    pub management_key: StoredSecret,
    pub system_bus: BusLink<SystemBus>,
    pub indicators: ChildNodes<OpenRouterCreditGroup>,
    pub state: GroupState,
}

fn model_ranking(input: OpenRouterCreditInput<'_>) -> Option<ModelSpendRanking<3>> {
    let spend = input
        .spend
        .get()
        .filter(|spend| spend_panel_visibility(spend) == Presence::Listed)?;
    ModelSpendRanking::new(
        "OpenRouter analytics, per local calendar span",
        [
            RankedSpan {
                heading: "Today",
                models: spend.today.models.clone(),
            },
            RankedSpan {
                heading: "Week",
                models: spend.week.models.clone(),
            },
            RankedSpan {
                heading: "Month",
                models: spend.month.models.clone(),
            },
        ],
    )
}

fn ranking_section(input: OpenRouterCreditInput<'_>, body: SectionBody) -> Section {
    input.spend.section(|_reading| body)
}

impl From<StoredSecret> for OpenRouterCreditGroup {
    fn from(management_key: StoredSecret) -> Self {
        let state = GroupState::from(IndicatorGroupKey::sole(
            IndicatorGroupFamily::OpenRouterCredit,
        ));
        Self {
            spend: LatestSourceValue::keyed_by_secret(&management_key),
            system_bus: BusLink::Connecting,
            indicators: ChildNodes::default()
                .toasting(
                    &state,
                    OpenRouterCreditKey::CreditSpend,
                    AlertWatch::Unwatched,
                    CreditSpend::default(),
                )
                .quiet(
                    &state,
                    OpenRouterCreditKey::StrictBudget,
                    StrictBudget::from(&management_key),
                )
                .quiet(
                    &state,
                    OpenRouterCreditKey::BestModels,
                    BestModels::from(&management_key),
                )
                .quiet(
                    &state,
                    OpenRouterCreditKey::MostUsedModel,
                    MostUsedModel::<OpenRouterCreditGroup, 3>::new(
                        OpenRouterSpendSource::NAME,
                        model_ranking,
                        ranking_section,
                    ),
                )
                .quiet(
                    &state,
                    OpenRouterCreditKey::MostUsedSpend,
                    MostUsedSpend::<OpenRouterCreditGroup, 3>::new(
                        OpenRouterSpendSource::NAME,
                        model_ranking,
                        ranking_section,
                    ),
                ),
            management_key,
            state,
        }
    }
}

impl From<KeyedChildEvent<OpenRouterCreditKey, OpenRouterIndicatorMessage>>
    for OpenRouterCreditMessage
{
    fn from(event: KeyedChildEvent<OpenRouterCreditKey, OpenRouterIndicatorMessage>) -> Self {
        OpenRouterCreditMessage::Indicator(event)
    }
}

impl From<NodeStateMessage> for OpenRouterCreditMessage {
    fn from(message: NodeStateMessage) -> Self {
        OpenRouterCreditMessage::State(message)
    }
}

impl Index<OpenRouterCreditKey> for OpenRouterCreditGroup {
    type Output = dyn IndicatorNode<OpenRouterCreditGroup>;

    fn index(&self, key: OpenRouterCreditKey) -> &Self::Output {
        &self.indicators[key]
    }
}

impl PanelNode for OpenRouterCreditGroup {
    type ChildKey = OpenRouterCreditKey;
    type Child = dyn IndicatorNode<OpenRouterCreditGroup>;
    type ChildMessage = OpenRouterIndicatorMessage;
    type ChildInput<'parent> = OpenRouterCreditInput<'parent>;
    type Message = OpenRouterCreditMessage;

    fn child_keys(&self) -> impl Iterator<Item = OpenRouterCreditKey> {
        self.indicators.entries.keys().copied()
    }
}

impl Display for OpenRouterCreditGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::OpenRouterCredit.title())
    }
}

impl OpenRouterCreditGroup {
    const fn input(&self) -> OpenRouterCreditInput<'_> {
        OpenRouterCreditInput {
            spend: &self.spend,
            management_key: &self.management_key,
            system_bus: &self.system_bus,
            group_state: &self.state,
        }
    }

    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, OpenRouterCreditMessage>> {
        self.indicators
            .menu_rows(self.input(), &self.state, config, clock, layout)
    }

    #[must_use]
    pub fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
    ) -> Element<'node, OpenRouterCreditMessage> {
        self.indicators.group_view(
            GroupHeadline {
                title: self.to_string(),
                icon: IconGlyph::from(SimpleIcon::OpenRouter)
                    .view(config.theme.font.icon_size_px, text_color),
                value: self.indicators.value(
                    OpenRouterCreditKey::CreditSpend,
                    self.input(),
                    config,
                    clock,
                ),
                gestures: NodeGestures::default(),
            },
            self.input(),
            &self.state,
            config,
            clock,
            placement,
        )
    }

    #[must_use]
    pub fn card(&self, row: &NodeName, config: &Config, clock: Clock) -> CardOffer {
        let headline = NodeName::fixed(OpenRouterCreditKey::CreditSpend.title());
        self.indicators.named_card(
            self.state.headline_row(row, &headline),
            self.input(),
            config,
            clock,
        )
    }

    pub fn update(
        &mut self,
        message: OpenRouterCreditMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<OpenRouterCreditMessage> {
        match message {
            OpenRouterCreditMessage::Spend(delivery) => {
                self.spend.receive(delivery, clock);
                self.indicators.reading_changed(
                    OpenRouterCreditKey::CreditSpend,
                    OpenRouterCreditInput {
                        spend: &self.spend,
                        management_key: &self.management_key,
                        system_bus: &self.system_bus,
                        group_state: &self.state,
                    },
                    &self.state,
                    config,
                    clock,
                )
            }
            OpenRouterCreditMessage::Indicator(KeyedChildEvent { key, event }) => {
                self.indicators.update(
                    key,
                    event,
                    OpenRouterCreditInput {
                        spend: &self.spend,
                        management_key: &self.management_key,
                        system_bus: &self.system_bus,
                        group_state: &self.state,
                    },
                    &self.state,
                    config,
                    clock,
                )
            }
            OpenRouterCreditMessage::State(message) => {
                self.system_bus.adopt(&message);
                self.indicators.state_changed(message, &mut self.state)
            }
        }
    }

    pub fn subscription(&self, config: &Config) -> Subscription<OpenRouterCreditMessage> {
        let shared_readings = match self.indicators.liveness_among(
            [
                OpenRouterCreditKey::CreditSpend,
                OpenRouterCreditKey::MostUsedModel,
                OpenRouterCreditKey::MostUsedSpend,
            ],
            &self.state,
        ) {
            Liveness::Closed => Subscription::none(),
            Liveness::Open | Liveness::Shown => match &self.management_key {
                StoredSecret::Absent => Subscription::none(),
                StoredSecret::Present(management_key) => {
                    let budget = &config.panel_menus.services.openrouter_credit;
                    self.system_bus
                        .subscription(|system_bus| {
                            source_subscription(OpenRouterSpendSource {
                                system_bus,
                                open_router_account: OpenRouterAccount {
                                    management_key: management_key.clone(),
                                    budget: SpendBudget {
                                        monthly_limit_usd: budget.monthly_budget_usd,
                                    },
                                    daily_warning_usd: budget.daily_warning_usd,
                                },
                            })
                        })
                        .map(OpenRouterCreditMessage::Spend)
                }
            },
        };
        Subscription::batch([
            shared_readings,
            self.indicators
                .subscription(self.input(), &self.state, config),
        ])
    }
}
