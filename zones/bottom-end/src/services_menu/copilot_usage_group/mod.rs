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
    indicator_keys::copilot_usage_indicators::CopilotUsageKey,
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
    pub indicators: ChildNodes<CopilotUsageGroup>,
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
        let state = GroupState::from(IndicatorGroupKey::sole(IndicatorGroupFamily::CopilotUsage));
        Self {
            cli: LatestSourceValue::default(),
            system_bus: BusLink::Connecting,
            indicators: ChildNodes::default()
                .toasting(
                    &state,
                    CopilotUsageKey::MeteredQuota,
                    AlertWatch::Unwatched,
                    CopilotMeteredQuota::from(&gh_auth_token),
                )
                .quiet(
                    &state,
                    CopilotUsageKey::FreeQuota,
                    CopilotFreeQuota::from(&gh_auth_token),
                )
                .toasting(
                    &state,
                    CopilotUsageKey::CliSpend,
                    AlertWatch::Unwatched,
                    CopilotCliSpend::default(),
                )
                .quiet(
                    &state,
                    CopilotUsageKey::MostUsedModel,
                    MostUsedModel::<CopilotUsageGroup, 1>::new(
                        CopilotCcusageSource::NAME,
                        model_ranking,
                        ranking_section,
                    ),
                )
                .quiet(
                    &state,
                    CopilotUsageKey::MostUsedSpend,
                    MostUsedSpend::<CopilotUsageGroup, 1>::new(
                        CopilotCcusageSource::NAME,
                        model_ranking,
                        ranking_section,
                    ),
                ),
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
        &self.indicators[key]
    }
}

impl PanelNode for CopilotUsageGroup {
    type ChildKey = CopilotUsageKey;
    type Child = dyn IndicatorNode<CopilotUsageGroup>;
    type ChildMessage = CopilotIndicatorMessage;
    type ChildInput<'parent> = CopilotUsageInput<'parent>;
    type Message = CopilotUsageMessage;

    fn child_keys(&self) -> impl Iterator<Item = CopilotUsageKey> {
        self.indicators.entries.keys().copied()
    }
}

impl Display for CopilotUsageGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::CopilotUsage.title())
    }
}

impl CopilotUsageGroup {
    const fn input(&self) -> CopilotUsageInput<'_> {
        CopilotUsageInput {
            cli: &self.cli,
            gh_auth_token: &self.gh_auth_token,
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
    ) -> Vec<MenuItem<'node, CopilotUsageMessage>> {
        self.indicators
            .menu_rows(self.input(), &self.state, config, clock, layout)
    }

    #[must_use]
    pub fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
    ) -> Element<'node, CopilotUsageMessage> {
        self.indicators.group_view(
            GroupHeadline {
                title: self.to_string(),
                icon: IconGlyph::from(SimpleIcon::GitHubCopilot)
                    .view(config.theme.font.icon_size_px, text_color),
                value: self.indicators.value(
                    CopilotUsageKey::MeteredQuota,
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
        let headline = NodeName::fixed(CopilotUsageKey::MeteredQuota.title());
        self.indicators.named_card(
            self.state.headline_row(row, &headline),
            self.input(),
            config,
            clock,
        )
    }

    pub fn update(
        &mut self,
        message: CopilotUsageMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<CopilotUsageMessage> {
        match message {
            CopilotUsageMessage::Cli(delivery) => {
                self.cli.receive(delivery, clock);
                self.indicators.reading_changed(
                    CopilotUsageKey::CliSpend,
                    CopilotUsageInput {
                        cli: &self.cli,
                        gh_auth_token: &self.gh_auth_token,
                        system_bus: &self.system_bus,
                        group_state: &self.state,
                    },
                    &self.state,
                    config,
                    clock,
                )
            }
            CopilotUsageMessage::Indicator(KeyedChildEvent { key, event }) => {
                self.indicators.update(
                    key,
                    event,
                    CopilotUsageInput {
                        cli: &self.cli,
                        gh_auth_token: &self.gh_auth_token,
                        system_bus: &self.system_bus,
                        group_state: &self.state,
                    },
                    &self.state,
                    config,
                    clock,
                )
            }
            CopilotUsageMessage::State(message) => {
                self.system_bus.adopt(&message);
                self.indicators.state_changed(message, &mut self.state)
            }
        }
    }

    pub fn subscription(&self, config: &Config) -> Subscription<CopilotUsageMessage> {
        let shared_readings = match self.indicators.liveness_among(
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
            self.indicators
                .subscription(self.input(), &self.state, config),
        ])
    }
}
