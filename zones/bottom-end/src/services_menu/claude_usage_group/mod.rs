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
    group_state_changed, panel_node::PanelNode, toasting_indicator,
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    glyph_icons::{icon_glyph::IconGlyph, simple_icons::SimpleIcon},
    hover_cards::{
        hover_card_body::{Section, SectionBody, shown_hover_card::AlertWatch},
        latest_source_value::LatestSourceValue,
    },
    indicator_group_key::IndicatorGroupFamily,
    indicator_keys::claude_usage_indicators::ClaudeUsageKey,
    menu_handles::menu_group_keys::ServicesGroupKey,
};
use sottomano_system_readings::{
    Source,
    ai_usage_spend::claude_usage::{
        ClaudeCcusageBlock, ClaudeCcusageBlockSource, ClaudeCcusageModels,
        ClaudeCcusageModelsSource, ClaudeCcusagePeriods, ClaudeCcusagePeriodsSource,
        ClaudeEnterpriseSpend, ClaudeEnterpriseSpendSource, ClaudeOrganization,
        ClaudeOrganizationSource, ClaudeUsageWindows, ClaudeUsageWindowsSource,
        SubscriptionCoverage,
    },
    system_protocol_clients::dbus_desktop_buses::SystemBus,
};
use sottomano_toml_config::{Config, secrets::StoredSecret};

use self::{
    ccusage_block::CcusageBlock, ccusage_periods::CcusagePeriods,
    enterprise_spend::EnterpriseSpend, usage_windows::UsageWindows,
};
use crate::services_menu::{
    ServicesMenu,
    menu_routing::ServicesMenuMessage,
    model_spend_ranking_table::{ModelSpendRanking, RankedSpan},
    most_used_model::{MostUsedModel, MostUsedSpend},
};

mod ccusage_block;
mod ccusage_periods;
mod enterprise_spend;
mod usage_windows;

#[derive(Debug, Clone)]
pub enum ClaudeIndicatorMessage {
    UsageWindows(
        Box<Result<ClaudeUsageWindows, <ClaudeUsageWindowsSource as Source>::SourceError>>,
    ),
    EnterpriseSpend(
        Result<ClaudeEnterpriseSpend, <ClaudeEnterpriseSpendSource as Source>::SourceError>,
    ),
    Organization(Result<ClaudeOrganization, <ClaudeOrganizationSource as Source>::SourceError>),
    CcusagePeriods(
        Result<ClaudeCcusagePeriods, <ClaudeCcusagePeriodsSource as Source>::SourceError>,
    ),
    CcusageBlock(Result<ClaudeCcusageBlock, <ClaudeCcusageBlockSource as Source>::SourceError>),
}

#[derive(Debug, Clone)]
pub enum ClaudeUsageMessage {
    Models(Result<ClaudeCcusageModels, <ClaudeCcusageModelsSource as Source>::SourceError>),
    Indicator(KeyedChildEvent<ClaudeUsageKey, ClaudeIndicatorMessage>),
    State(NodeStateMessage),
}

#[derive(Clone, Copy)]
pub struct ClaudeUsageInput<'parent> {
    pub models: &'parent LatestSourceValue<ClaudeCcusageModelsSource>,
    pub credentials: &'parent StoredSecret,
    pub system_bus: &'parent BusLink<SystemBus>,
    pub group_state: &'parent GroupState,
}

pub struct ClaudeUsageGroup {
    pub models: LatestSourceValue<ClaudeCcusageModelsSource>,
    pub credentials: StoredSecret,
    pub system_bus: BusLink<SystemBus>,
    pub indicators: BTreeMap<ClaudeUsageKey, Box<dyn IndicatorNode<ClaudeUsageGroup>>>,
    pub state: GroupState,
}

fn model_ranking(input: ClaudeUsageInput<'_>) -> Option<ModelSpendRanking<3>> {
    let models = input.models.get()?;
    ModelSpendRanking::new(
        "ccusage, local Claude Code logs, API list prices",
        [
            RankedSpan {
                heading: "Today",
                models: models.today.clone(),
            },
            RankedSpan {
                heading: "Week",
                models: models.week.clone(),
            },
            RankedSpan {
                heading: "Month",
                models: models.month.clone(),
            },
        ],
    )
}

fn billed_model_ranking(input: ClaudeUsageInput<'_>) -> Option<ModelSpendRanking<3>> {
    match input.models.get()?.subscription_coverage {
        SubscriptionCoverage::Uncovered => model_ranking(input),
        SubscriptionCoverage::Covered => None,
    }
}

fn ranking_section(input: ClaudeUsageInput<'_>, body: SectionBody) -> Section {
    input.models.section(|_reading| body)
}

impl From<StoredSecret> for ClaudeUsageGroup {
    fn from(credentials: StoredSecret) -> Self {
        let state = GroupState::default();
        Self {
            models: LatestSourceValue::default(),
            system_bus: BusLink::Connecting,
            indicators: {
                let indicators: [(ClaudeUsageKey, Box<dyn IndicatorNode<ClaudeUsageGroup>>); 6] = [
                    (
                        ClaudeUsageKey::UsageWindows,
                        toasting_indicator(AlertWatch::Unwatched, UsageWindows::from(&credentials)),
                    ),
                    (
                        ClaudeUsageKey::EnterpriseSpend,
                        toasting_indicator(
                            AlertWatch::Unwatched,
                            EnterpriseSpend::from(&credentials),
                        ),
                    ),
                    (
                        ClaudeUsageKey::CcusagePeriods,
                        toasting_indicator(AlertWatch::Unwatched, CcusagePeriods::default()),
                    ),
                    (
                        ClaudeUsageKey::CcusageBlock,
                        Box::new(CcusageBlock::default()),
                    ),
                    (
                        ClaudeUsageKey::MostUsedModel,
                        Box::new(MostUsedModel::<ClaudeUsageGroup, 3>::new(
                            ClaudeCcusageModelsSource::NAME,
                            model_ranking,
                            ranking_section,
                        )),
                    ),
                    (
                        ClaudeUsageKey::MostUsedSpend,
                        Box::new(MostUsedSpend::<ClaudeUsageGroup, 3>::new(
                            ClaudeCcusageModelsSource::NAME,
                            billed_model_ranking,
                            ranking_section,
                        )),
                    ),
                ];
                BTreeMap::from(indicators)
            },
            credentials,
            state,
        }
    }
}

impl From<KeyedChildEvent<ClaudeUsageKey, ClaudeIndicatorMessage>> for ClaudeUsageMessage {
    fn from(event: KeyedChildEvent<ClaudeUsageKey, ClaudeIndicatorMessage>) -> Self {
        ClaudeUsageMessage::Indicator(event)
    }
}

impl From<NodeStateMessage> for ClaudeUsageMessage {
    fn from(message: NodeStateMessage) -> Self {
        ClaudeUsageMessage::State(message)
    }
}

impl Index<ClaudeUsageKey> for ClaudeUsageGroup {
    type Output = dyn IndicatorNode<ClaudeUsageGroup>;

    fn index(&self, key: ClaudeUsageKey) -> &Self::Output {
        self.indicators[&key].as_ref()
    }
}

impl PanelNode for ClaudeUsageGroup {
    type ChildKey = ClaudeUsageKey;
    type Child = dyn IndicatorNode<ClaudeUsageGroup>;
    type ChildMessage = ClaudeIndicatorMessage;
    type ChildInput<'parent> = ClaudeUsageInput<'parent>;
    type Message = ClaudeUsageMessage;

    fn child_keys(&self) -> impl Iterator<Item = ClaudeUsageKey> {
        self.indicators.keys().copied()
    }
}

impl Display for ClaudeUsageGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::ClaudeUsage.title())
    }
}

impl GroupNode for ClaudeUsageGroup {
    type Parent = ServicesMenu;

    fn group_state(&self) -> &GroupState {
        &self.state
    }

    fn child_input(&self, (): ()) -> ClaudeUsageInput<'_> {
        ClaudeUsageInput {
            models: &self.models,
            credentials: &self.credentials,
            system_bus: &self.system_bus,
            group_state: &self.state,
        }
    }

    fn node_glyph(&self) -> IconGlyph {
        SimpleIcon::Claude.into()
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
            value: self[ClaudeUsageKey::UsageWindows].headline_value(
                ClaudeUsageKey::UsageWindows,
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
        self[ClaudeUsageKey::UsageWindows].hover_card(self.child_input(input), config, clock)
    }

    fn update(
        &mut self,
        group_key: &ServicesGroupKey,
        message: ClaudeUsageMessage,
        _input: (),
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ClaudeUsageMessage> {
        match message {
            ClaudeUsageMessage::Models(delivery) => {
                self.models.receive(delivery, clock);
                NodeAction::None
            }
            ClaudeUsageMessage::Indicator(KeyedChildEvent { key, event }) => {
                Self::update_indicator(
                    &mut self.indicators,
                    KeyedChildEvent { key, event },
                    ClaudeUsageInput {
                        models: &self.models,
                        credentials: &self.credentials,
                        system_bus: &self.system_bus,
                        group_state: &self.state,
                    },
                    group_key,
                    &self.state,
                    config,
                    clock,
                )
            }
            ClaudeUsageMessage::State(message) => {
                self.system_bus.adopt(&message);
                group_state_changed(&mut self.indicators, message, group_key, &mut self.state)
            }
        }
    }

    fn subscription(&self, input: (), config: &Config) -> Subscription<ClaudeUsageMessage> {
        let shared_readings = match self.liveness_among(
            [ClaudeUsageKey::MostUsedModel, ClaudeUsageKey::MostUsedSpend],
            &self.state,
        ) {
            Liveness::Closed => Subscription::none(),
            Liveness::Open | Liveness::Shown => source_subscription(ClaudeCcusageModelsSource {
                stored_secret: self.credentials.clone(),
            })
            .map(ClaudeUsageMessage::Models),
        };
        Subscription::batch([
            shared_readings,
            self.indicator_subscriptions(self.child_input(input), &self.state, config),
        ])
    }
}

impl From<KeyedGroupMessage<ServicesGroupKey, ClaudeUsageMessage>> for ServicesMenuMessage {
    fn from(keyed: KeyedGroupMessage<ServicesGroupKey, ClaudeUsageMessage>) -> Self {
        ServicesMenuMessage::ClaudeUsage(keyed.message)
    }
}

impl TryFrom<ServicesMenuMessage> for ClaudeUsageMessage {
    type Error = ServicesMenuMessage;

    fn try_from(message: ServicesMenuMessage) -> Result<Self, ServicesMenuMessage> {
        match message {
            ServicesMenuMessage::ClaudeUsage(message) => Ok(message),
            other => Err(other),
        }
    }
}
