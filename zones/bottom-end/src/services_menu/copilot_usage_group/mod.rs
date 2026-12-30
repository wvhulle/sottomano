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
    indicator_keys::copilot_usage_indicators::CopilotUsageKey,
    menu_handles::menu_group_keys::ServicesGroupKey,
};
use sottomano_system_readings::{
    Source,
    ai_usage_spend::{
        calendar_spend_forecast::SpendBudget,
        copilot_usage::{
            CopilotCcusage, CopilotCcusageSource, CopilotFree, CopilotFreeSource, CopilotMetered,
            CopilotMeteredSource,
        },
    },
    system_protocol_clients::dbus_desktop_buses::SystemBus,
};
use sottomano_toml_config::{Config, secrets::StoredSecret};

use self::{
    cli_spend::{CopilotCliSpend, copilot_ccusage_panel_visibility},
    free_quota::CopilotFreeQuota,
    metered_quota::CopilotMeteredQuota,
};
use crate::services_menu::{
    ServicesMenu,
    menu_routing::ServicesMenuMessage,
    model_spend_ranking_table::{ModelSpendRanking, RankedSpan},
    most_used_model::{MostUsedModel, MostUsedSpend},
};

mod cli_spend;
mod free_quota;
mod metered_quota;

#[derive(Debug, Clone)]
pub enum CopilotIndicatorMessage {
    MeteredQuota(Result<CopilotMetered, <CopilotMeteredSource as Source>::SourceError>),
    FreeQuota(Result<CopilotFree, <CopilotFreeSource as Source>::SourceError>),
}

#[derive(Debug, Clone)]
pub enum CopilotUsageMessage {
    Cli(Result<CopilotCcusage, <CopilotCcusageSource as Source>::SourceError>),
    Indicator(KeyedChildEvent<CopilotUsageKey, CopilotIndicatorMessage>),
    State(NodeStateMessage),
}

#[derive(Clone, Copy)]
pub struct CopilotUsageInput<'parent> {
    pub cli: &'parent LatestSourceValue<CopilotCcusageSource>,
    pub gh_auth_token: &'parent StoredSecret,
    pub system_bus: &'parent BusLink<SystemBus>,
    pub group_state: &'parent GroupState,
}

pub struct CopilotUsageGroup {
    pub cli: LatestSourceValue<CopilotCcusageSource>,
    pub gh_auth_token: StoredSecret,
    pub system_bus: BusLink<SystemBus>,
    pub indicators: BTreeMap<CopilotUsageKey, Box<dyn IndicatorNode<CopilotUsageGroup>>>,
    pub state: GroupState,
}

fn model_ranking(input: CopilotUsageInput<'_>) -> Option<ModelSpendRanking<1>> {
    let cli = input
        .cli
        .get()
        .filter(|ccusage| copilot_ccusage_panel_visibility(ccusage) == Presence::Listed)?;
    ModelSpendRanking::new(
        "ccusage, local Copilot CLI session data",
        [RankedSpan {
            heading: "Month",
            models: cli.period.usage.models.clone(),
        }],
    )
}

fn ranking_section(input: CopilotUsageInput<'_>, body: SectionBody) -> Section {
    input.cli.section(|_reading| body)
}

impl From<StoredSecret> for CopilotUsageGroup {
    fn from(gh_auth_token: StoredSecret) -> Self {
        let state = GroupState::default();
        Self {
            cli: LatestSourceValue::default(),
            system_bus: BusLink::Connecting,
            indicators: {
                let indicators: [(CopilotUsageKey, Box<dyn IndicatorNode<CopilotUsageGroup>>); 5] = [
                    (
                        CopilotUsageKey::MeteredQuota,
                        toasting_indicator(
                            AlertWatch::Unwatched,
                            CopilotMeteredQuota::from(&gh_auth_token),
                        ),
                    ),
                    (
                        CopilotUsageKey::FreeQuota,
                        Box::new(CopilotFreeQuota::from(&gh_auth_token)),
                    ),
                    (
                        CopilotUsageKey::CliSpend,
                        toasting_indicator(AlertWatch::Unwatched, CopilotCliSpend::default()),
                    ),
                    (
                        CopilotUsageKey::MostUsedModel,
                        Box::new(MostUsedModel::<CopilotUsageGroup, 1>::new(
                            CopilotCcusageSource::NAME,
                            model_ranking,
                            ranking_section,
                        )),
                    ),
                    (
                        CopilotUsageKey::MostUsedSpend,
                        Box::new(MostUsedSpend::<CopilotUsageGroup, 1>::new(
                            CopilotCcusageSource::NAME,
                            model_ranking,
                            ranking_section,
                        )),
                    ),
                ];
                BTreeMap::from(indicators)
            },
            gh_auth_token,
            state,
        }
    }
}

impl From<KeyedChildEvent<CopilotUsageKey, CopilotIndicatorMessage>> for CopilotUsageMessage {
    fn from(event: KeyedChildEvent<CopilotUsageKey, CopilotIndicatorMessage>) -> Self {
        CopilotUsageMessage::Indicator(event)
    }
}

impl From<NodeStateMessage> for CopilotUsageMessage {
    fn from(message: NodeStateMessage) -> Self {
        CopilotUsageMessage::State(message)
    }
}

impl Index<CopilotUsageKey> for CopilotUsageGroup {
    type Output = dyn IndicatorNode<CopilotUsageGroup>;

    fn index(&self, key: CopilotUsageKey) -> &Self::Output {
        self.indicators[&key].as_ref()
    }
}

impl PanelNode for CopilotUsageGroup {
    type ChildKey = CopilotUsageKey;
    type Child = dyn IndicatorNode<CopilotUsageGroup>;
    type ChildMessage = CopilotIndicatorMessage;
    type ChildInput<'parent> = CopilotUsageInput<'parent>;
    type Message = CopilotUsageMessage;

    fn child_keys(&self) -> impl Iterator<Item = CopilotUsageKey> {
        self.indicators.keys().copied()
    }
}

impl Display for CopilotUsageGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::CopilotUsage.title())
    }
}

impl GroupNode for CopilotUsageGroup {
    type Parent = ServicesMenu;

    fn group_state(&self) -> &GroupState {
        &self.state
    }

    fn child_input(&self, (): ()) -> CopilotUsageInput<'_> {
        CopilotUsageInput {
            cli: &self.cli,
            gh_auth_token: &self.gh_auth_token,
            system_bus: &self.system_bus,
            group_state: &self.state,
        }
    }

    fn node_glyph(&self) -> IconGlyph {
        SimpleIcon::GitHubCopilot.into()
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
            value: self[CopilotUsageKey::MeteredQuota].headline_value(
                CopilotUsageKey::MeteredQuota,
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
        self[CopilotUsageKey::MeteredQuota].hover_card(self.child_input(input), config, clock)
    }

    fn update(
        &mut self,
        group_key: &ServicesGroupKey,
        message: CopilotUsageMessage,
        _input: (),
        config: &Config,
        clock: Clock,
    ) -> NodeAction<CopilotUsageMessage> {
        match message {
            CopilotUsageMessage::Cli(delivery) => {
                self.cli.receive(delivery, clock);
                Self::readings_changed(
                    &mut self.indicators,
                    |changed_key| *changed_key == CopilotUsageKey::CliSpend,
                    CopilotUsageInput {
                        cli: &self.cli,
                        gh_auth_token: &self.gh_auth_token,
                        system_bus: &self.system_bus,
                        group_state: &self.state,
                    },
                    group_key,
                    config,
                    clock,
                )
            }
            CopilotUsageMessage::Indicator(KeyedChildEvent { key, event }) => {
                Self::update_indicator(
                    &mut self.indicators,
                    KeyedChildEvent { key, event },
                    CopilotUsageInput {
                        cli: &self.cli,
                        gh_auth_token: &self.gh_auth_token,
                        system_bus: &self.system_bus,
                        group_state: &self.state,
                    },
                    group_key,
                    &self.state,
                    config,
                    clock,
                )
            }
            CopilotUsageMessage::State(message) => {
                self.system_bus.adopt(&message);
                group_state_changed(&mut self.indicators, message, group_key, &mut self.state)
            }
        }
    }

    fn subscription(&self, input: (), config: &Config) -> Subscription<CopilotUsageMessage> {
        let shared_readings = match self.liveness_among(
            [
                CopilotUsageKey::CliSpend,
                CopilotUsageKey::MostUsedModel,
                CopilotUsageKey::MostUsedSpend,
            ],
            &self.state,
        ) {
            Liveness::Closed => Subscription::none(),
            Liveness::Open | Liveness::Shown => source_subscription(CopilotCcusageSource {
                spend_budget: SpendBudget {
                    monthly_limit_usd: config.panel_menus.services.copilot_usage.monthly_budget_usd,
                },
            })
            .map(CopilotUsageMessage::Cli),
        };
        Subscription::batch([
            shared_readings,
            self.indicator_subscriptions(self.child_input(input), &self.state, config),
        ])
    }
}

impl From<KeyedGroupMessage<ServicesGroupKey, CopilotUsageMessage>> for ServicesMenuMessage {
    fn from(keyed: KeyedGroupMessage<ServicesGroupKey, CopilotUsageMessage>) -> Self {
        ServicesMenuMessage::CopilotUsage(keyed.message)
    }
}

impl TryFrom<ServicesMenuMessage> for CopilotUsageMessage {
    type Error = ServicesMenuMessage;

    fn try_from(message: ServicesMenuMessage) -> Result<Self, ServicesMenuMessage> {
        match message {
            ServicesMenuMessage::CopilotUsage(message) => Ok(message),
            other => Err(other),
        }
    }
}
