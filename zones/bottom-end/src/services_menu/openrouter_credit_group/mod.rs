use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::theming::text_color;
use iced::Subscription;
use sottomano_panel_nodes::group_indicators::node_tree::{
    BusLink, CardOffer, DrawPlacement, GroupHeadline, GroupNode, GroupState, IndicatorNode,
    KeyedChildEvent, KeyedGroupMessage, Liveness, NodeAction, NodeGestures, NodeStateMessage,
    Presence, group_state_changed, panel_node::PanelNode, toasting_indicator,
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    glyph_icons::{icon_glyph::IconGlyph, simple_icons::SimpleIcon},
    hover_cards::{
        hover_card_body::{Section, SectionBody, shown_hover_card::AlertWatch},
        latest_source_value::LatestSourceValue,
    },
    indicator_group_key::IndicatorGroupFamily,
    indicator_keys::openrouter_credit_indicators::OpenRouterCreditKey,
    menu_handles::menu_group_keys::ServicesGroupKey,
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
    ServicesMenu,
    menu_routing::ServicesMenuMessage,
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
    pub indicators: BTreeMap<OpenRouterCreditKey, Box<dyn IndicatorNode<OpenRouterCreditGroup>>>,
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
        let state = GroupState::default();
        Self {
            spend: LatestSourceValue::keyed_by_secret(&management_key),
            system_bus: BusLink::Connecting,
            indicators: {
                let indicators: [(
                    OpenRouterCreditKey,
                    Box<dyn IndicatorNode<OpenRouterCreditGroup>>,
                ); 5] = [
                    (
                        OpenRouterCreditKey::CreditSpend,
                        toasting_indicator(AlertWatch::Unwatched, CreditSpend::default()),
                    ),
                    (
                        OpenRouterCreditKey::StrictBudget,
                        Box::new(StrictBudget::from(&management_key)),
                    ),
                    (
                        OpenRouterCreditKey::BestModels,
                        Box::new(BestModels::from(&management_key)),
                    ),
                    (
                        OpenRouterCreditKey::MostUsedModel,
                        Box::new(MostUsedModel::<OpenRouterCreditGroup, 3>::new(
                            OpenRouterSpendSource::NAME,
                            model_ranking,
                            ranking_section,
                        )),
                    ),
                    (
                        OpenRouterCreditKey::MostUsedSpend,
                        Box::new(MostUsedSpend::<OpenRouterCreditGroup, 3>::new(
                            OpenRouterSpendSource::NAME,
                            model_ranking,
                            ranking_section,
                        )),
                    ),
                ];
                BTreeMap::from(indicators)
            },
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
        self.indicators[&key].as_ref()
    }
}

impl PanelNode for OpenRouterCreditGroup {
    type ChildKey = OpenRouterCreditKey;
    type Child = dyn IndicatorNode<OpenRouterCreditGroup>;
    type ChildMessage = OpenRouterIndicatorMessage;
    type ChildInput<'parent> = OpenRouterCreditInput<'parent>;
    type Message = OpenRouterCreditMessage;

    fn child_keys(&self) -> impl Iterator<Item = OpenRouterCreditKey> {
        self.indicators.keys().copied()
    }
}

impl Display for OpenRouterCreditGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::OpenRouterCredit.title())
    }
}

impl GroupNode for OpenRouterCreditGroup {
    type Parent = ServicesMenu;

    fn group_state(&self) -> &GroupState {
        &self.state
    }

    fn child_input(&self, (): ()) -> OpenRouterCreditInput<'_> {
        OpenRouterCreditInput {
            spend: &self.spend,
            management_key: &self.management_key,
            system_bus: &self.system_bus,
            group_state: &self.state,
        }
    }

    fn node_glyph(&self) -> IconGlyph {
        SimpleIcon::OpenRouter.into()
    }

    fn headline<'node>(
        &'node self,
        input: (),
        config: &'node Config,
        clock: Clock,
        _placement: DrawPlacement,
    ) -> GroupHeadline<'node, Self::Message> {
        GroupHeadline {
            title: self.to_string(),
            icon: self
                .node_glyph()
                .view(config.theme.font.icon_size_px, text_color),
            value: self[OpenRouterCreditKey::CreditSpend].headline_value(
                OpenRouterCreditKey::CreditSpend,
                self.child_input(input),
                config,
                clock,
            ),
            gestures: NodeGestures::default(),
        }
    }

    fn headline_card<'node>(
        &'node self,
        input: (),
        config: &'node Config,
        clock: Clock,
    ) -> CardOffer {
        self[OpenRouterCreditKey::CreditSpend].hover_card(self.child_input(input), config, clock)
    }

    fn update(
        &mut self,
        group_key: &ServicesGroupKey,
        message: OpenRouterCreditMessage,
        _input: (),
        config: &Config,
        clock: Clock,
    ) -> NodeAction<OpenRouterCreditMessage> {
        match message {
            OpenRouterCreditMessage::Spend(delivery) => {
                self.spend.receive(delivery, clock);
                Self::readings_changed(
                    &mut self.indicators,
                    |changed_key| *changed_key == OpenRouterCreditKey::CreditSpend,
                    OpenRouterCreditInput {
                        spend: &self.spend,
                        management_key: &self.management_key,
                        system_bus: &self.system_bus,
                        group_state: &self.state,
                    },
                    group_key,
                    config,
                    clock,
                )
            }
            OpenRouterCreditMessage::Indicator(KeyedChildEvent { key, event }) => {
                Self::update_indicator(
                    &mut self.indicators,
                    KeyedChildEvent { key, event },
                    OpenRouterCreditInput {
                        spend: &self.spend,
                        management_key: &self.management_key,
                        system_bus: &self.system_bus,
                        group_state: &self.state,
                    },
                    group_key,
                    &self.state,
                    config,
                    clock,
                )
            }
            OpenRouterCreditMessage::State(message) => {
                self.system_bus.adopt(&message);
                group_state_changed(&mut self.indicators, message, group_key, &mut self.state)
            }
        }
    }

    fn subscription(&self, input: (), config: &Config) -> Subscription<OpenRouterCreditMessage> {
        let shared_readings = match self.liveness_among(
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
            self.indicator_subscriptions(self.child_input(input), &self.state, config),
        ])
    }
}

impl From<KeyedGroupMessage<ServicesGroupKey, OpenRouterCreditMessage>> for ServicesMenuMessage {
    fn from(keyed: KeyedGroupMessage<ServicesGroupKey, OpenRouterCreditMessage>) -> Self {
        ServicesMenuMessage::OpenRouterCredit(keyed.message)
    }
}

impl TryFrom<ServicesMenuMessage> for OpenRouterCreditMessage {
    type Error = ServicesMenuMessage;

    fn try_from(message: ServicesMenuMessage) -> Result<Self, ServicesMenuMessage> {
        match message {
            ServicesMenuMessage::OpenRouterCredit(message) => Ok(message),
            other => Err(other),
        }
    }
}
