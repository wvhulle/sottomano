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
    KeyedChildEvent, Liveness, NodeAction, NodeGestures, NodeStateMessage, panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    glyph_icons::{icon_glyph::IconGlyph, simple_icons::SimpleIcon},
    hover_cards::{
        hover_card_body::{Section, SectionBody, shown_hover_card::AlertWatch},
        latest_source_value::LatestSourceValue,
    },
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupKey, NodeName},
    indicator_keys::claude_usage_indicators::ClaudeUsageKey,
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
    pub indicators: ChildNodes<ClaudeUsageGroup>,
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
        let state = GroupState::from(IndicatorGroupKey::sole(IndicatorGroupFamily::ClaudeUsage));
        Self {
            models: LatestSourceValue::default(),
            system_bus: BusLink::Connecting,
            indicators: ChildNodes::default()
                .toasting(
                    &state,
                    ClaudeUsageKey::UsageWindows,
                    AlertWatch::Unwatched,
                    UsageWindows::from(&credentials),
                )
                .toasting(
                    &state,
                    ClaudeUsageKey::EnterpriseSpend,
                    AlertWatch::Unwatched,
                    EnterpriseSpend::from(&credentials),
                )
                .toasting(
                    &state,
                    ClaudeUsageKey::CcusagePeriods,
                    AlertWatch::Unwatched,
                    CcusagePeriods::default(),
                )
                .quiet(
                    &state,
                    ClaudeUsageKey::CcusageBlock,
                    CcusageBlock::default(),
                )
                .quiet(
                    &state,
                    ClaudeUsageKey::MostUsedModel,
                    MostUsedModel::<ClaudeUsageGroup, 3>::new(
                        ClaudeCcusageModelsSource::NAME,
                        model_ranking,
                        ranking_section,
                    ),
                )
                .quiet(
                    &state,
                    ClaudeUsageKey::MostUsedSpend,
                    MostUsedSpend::<ClaudeUsageGroup, 3>::new(
                        ClaudeCcusageModelsSource::NAME,
                        billed_model_ranking,
                        ranking_section,
                    ),
                ),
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
        &self.indicators[key]
    }
}

impl PanelNode for ClaudeUsageGroup {
    type ChildKey = ClaudeUsageKey;
    type Child = dyn IndicatorNode<ClaudeUsageGroup>;
    type ChildMessage = ClaudeIndicatorMessage;
    type ChildInput<'parent> = ClaudeUsageInput<'parent>;
    type Message = ClaudeUsageMessage;

    fn child_keys(&self) -> impl Iterator<Item = ClaudeUsageKey> {
        self.indicators.entries.keys().copied()
    }
}

impl Display for ClaudeUsageGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::ClaudeUsage.title())
    }
}

impl ClaudeUsageGroup {
    const fn input(&self) -> ClaudeUsageInput<'_> {
        ClaudeUsageInput {
            models: &self.models,
            credentials: &self.credentials,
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
    ) -> Vec<MenuItem<'node, ClaudeUsageMessage>> {
        self.indicators
            .menu_rows(self.input(), &self.state, config, clock, layout)
    }

    #[must_use]
    pub fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
    ) -> Element<'node, ClaudeUsageMessage> {
        self.indicators.group_view(
            GroupHeadline {
                title: self.to_string(),
                icon: IconGlyph::from(SimpleIcon::Claude)
                    .view(config.theme.font.icon_size_px, text_color),
                value: self.indicators.value(
                    ClaudeUsageKey::UsageWindows,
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
        let headline = NodeName::fixed(ClaudeUsageKey::UsageWindows.title());
        self.indicators.named_card(
            self.state.headline_row(row, &headline),
            self.input(),
            config,
            clock,
        )
    }

    pub fn update(
        &mut self,
        message: ClaudeUsageMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ClaudeUsageMessage> {
        match message {
            ClaudeUsageMessage::Models(delivery) => {
                self.models.receive(delivery, clock);
                NodeAction::None
            }
            ClaudeUsageMessage::Indicator(KeyedChildEvent { key, event }) => {
                self.indicators.update(
                    key,
                    event,
                    ClaudeUsageInput {
                        models: &self.models,
                        credentials: &self.credentials,
                        system_bus: &self.system_bus,
                        group_state: &self.state,
                    },
                    &self.state,
                    config,
                    clock,
                )
            }
            ClaudeUsageMessage::State(message) => {
                self.system_bus.adopt(&message);
                self.indicators.state_changed(message, &mut self.state)
            }
        }
    }

    pub fn subscription(&self, config: &Config) -> Subscription<ClaudeUsageMessage> {
        let shared_readings = match self.indicators.liveness_among(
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
            self.indicators
                .subscription(self.input(), &self.state, config),
        ])
    }
}
