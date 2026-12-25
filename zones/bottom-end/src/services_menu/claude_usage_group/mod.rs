use std::marker::PhantomData;

use corredo::engagement::Engagement;
use sottomano_panel_nodes::group_indicators::{indicator_alert::ToastBell, node_tree::BusLink};
use sottomano_surfaces::{
    background_runtime::background_work::source_subscription,
    hover_cards::hover_card_body::shown_hover_card::AlertWatch,
};
use sottomano_system_readings::ai_usage_spend::claude_usage::{
    ClaudeCcusageBlockSource, ClaudeCcusageModelsSource, ClaudeCcusagePeriodsSource,
    ClaudeEnterpriseSpendSource, ClaudeUsageWindowsSource,
};
pub mod ccusage_block;
pub mod ccusage_periods;
mod enterprise_spend;
mod group_rows_view;
mod most_used_model;
pub mod usage_windows;

use corredo::{
    popovers::{MenuRow, MenuRowContent},
    theming::text_color,
};
use iced::{
    Alignment, Element, Subscription,
    widget::{Row, row},
};
use sottomano_panel_nodes::group_indicators::node_tree::{
    DrawPlacement, GroupState, IndicatorState, Liveness, NodeAction, NodeStateMessage, PanelItem,
    PanelNode, PinState,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{icon_glyph::IconGlyph, simple_icons::SimpleIcon},
    hover_cards::latest_source_value::LatestSourceValue,
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    shell_theme::menu_row_metrics::menu_metrics,
};
use sottomano_system_readings::{Source, ai_usage_spend::claude_usage::ClaudeCcusageModels};
use sottomano_toml_config::{Config, secrets::StoredSecret};

use self::{
    ccusage_block::{CcusageBlockMessage, CcusageBlockRow},
    ccusage_periods::{CcusagePeriodsMessage, CcusagePeriodsRow},
    enterprise_spend::{EnterpriseSpendMessage, EnterpriseSpendRow},
    usage_windows::{UsageWindowsMessage, UsageWindowsRow},
};
use crate::services_menu::most_used_model::{
    MOST_USED_MODEL_NAME, MOST_USED_SPEND_NAME, MostUsedModel, MostUsedSpend,
};

pub struct ClaudeUsageGroup {
    pub models: LatestSourceValue<ClaudeCcusageModelsSource>,
    pub credentials: StoredSecret,
    pub usage_windows: UsageWindowsRow,
    pub enterprise_spend: EnterpriseSpendRow,
    pub ccusage_periods: CcusagePeriodsRow,
    pub ccusage_block: CcusageBlockRow,
    pub most_used_model: MostUsedModel<ClaudeCcusageModelsSource, 3>,
    pub most_used_spend: MostUsedSpend<ClaudeCcusageModelsSource, 3>,
    pub state: GroupState,
}

#[derive(Debug, Clone)]
pub enum ClaudeUsageMessage {
    Models(Result<ClaudeCcusageModels, <ClaudeCcusageModelsSource as Source>::SourceError>),
    UsageWindows(UsageWindowsMessage),
    EnterpriseSpend(EnterpriseSpendMessage),
    CcusagePeriods(CcusagePeriodsMessage),
    CcusageBlock(CcusageBlockMessage),
    MostUsedModel(NodeStateMessage),
    MostUsedSpend(NodeStateMessage),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for ClaudeUsageMessage {
    fn from(message: NodeStateMessage) -> Self {
        ClaudeUsageMessage::State(message)
    }
}

impl ClaudeUsageGroup {
    #[must_use]
    pub fn new(credentials: StoredSecret) -> Self {
        let state = GroupState::from(IndicatorGroupIdentity::sole(
            IndicatorGroupFamily::ClaudeUsage,
        ));
        let row_state = |name| IndicatorState::from(state.row_key(&NodeName::fixed(name)));
        let alerting_state = |name| IndicatorState {
            bell: ToastBell::Present {
                default_watch: AlertWatch::Unwatched,
            },
            ..row_state(name)
        };
        Self {
            models: LatestSourceValue::default(),
            usage_windows: UsageWindowsRow {
                system_bus: BusLink::Connecting,
                windows: LatestSourceValue::keyed_by_secret(&credentials),
                credentials: credentials.clone(),
                state: alerting_state(ClaudeUsageWindowsSource::NAME),
            },
            enterprise_spend: EnterpriseSpendRow {
                system_bus: BusLink::Connecting,
                spend: LatestSourceValue::keyed_by_secret(&credentials),
                organization: LatestSourceValue::keyed_by_secret(&credentials),
                credentials: credentials.clone(),
                state: alerting_state(ClaudeEnterpriseSpendSource::NAME),
            },
            ccusage_periods: CcusagePeriodsRow {
                periods: LatestSourceValue::default(),
                credentials: credentials.clone(),
                state: alerting_state(ClaudeCcusagePeriodsSource::NAME),
            },
            ccusage_block: CcusageBlockRow {
                block: LatestSourceValue::default(),
                credentials: credentials.clone(),
                state: row_state(ClaudeCcusageBlockSource::NAME),
            },
            most_used_model: MostUsedModel {
                state: row_state(MOST_USED_MODEL_NAME),
                ranked_source: PhantomData,
            },
            most_used_spend: MostUsedSpend {
                state: row_state(MOST_USED_SPEND_NAME),
                ranked_source: PhantomData,
            },
            credentials,
            state,
        }
    }

    fn headline_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: DrawPlacement,
    ) -> Element<'node, ClaudeUsageMessage> {
        self.usage_windows
            .view(config, clock, place, (), &self.state)
            .map(ClaudeUsageMessage::UsageWindows)
    }

    fn forward_to_rows(
        &mut self,
        message: &NodeStateMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ClaudeUsageMessage> {
        NodeAction::Batch(vec![
            self.usage_windows
                .update(
                    UsageWindowsMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(ClaudeUsageMessage::UsageWindows),
            self.enterprise_spend
                .update(
                    EnterpriseSpendMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(ClaudeUsageMessage::EnterpriseSpend),
            self.ccusage_periods
                .update(
                    CcusagePeriodsMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(ClaudeUsageMessage::CcusagePeriods),
            self.ccusage_block
                .update(
                    CcusageBlockMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(ClaudeUsageMessage::CcusageBlock),
            self.most_used_model
                .update(message.clone(), config, clock, &self.state)
                .map(ClaudeUsageMessage::MostUsedModel),
            self.most_used_spend
                .update(message.clone(), config, clock, &self.state)
                .map(ClaudeUsageMessage::MostUsedSpend),
        ])
    }
}

impl PanelNode for ClaudeUsageGroup {
    type Message = ClaudeUsageMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, ClaudeUsageMessage> {
        fn icon_view<'node>(config: &Config) -> Element<'node, ClaudeUsageMessage> {
            IconGlyph::from(SimpleIcon::Claude).view(config.theme.font.icon_size_px, text_color)
        }

        match placement {
            DrawPlacement::MenuHeader(layout) | DrawPlacement::MenuRow(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config))
                    .value(self.headline_view(
                        config,
                        clock,
                        DrawPlacement::Handle(Engagement::default()),
                    ))
                    .toggles(self.state.toggles(
                        config,
                        [
                            self.usage_windows.state.bell,
                            self.enterprise_spend.state.bell,
                            self.ccusage_periods.state.bell,
                        ],
                    )),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => Row::with_children(
                (self.state.pin == PinState::Pinned)
                    .then(|| {
                        PanelItem::new(self.view(
                            config,
                            clock,
                            DrawPlacement::Handle(Engagement::default()),
                            (),
                            (),
                        ))
                        .group_view(&self.state, config)
                    })
                    .into_iter()
                    .chain(self.placed_rows(
                        config,
                        clock,
                        DrawPlacement::PanelItem,
                        |_row_state, element| element,
                    )),
            )
            .align_y(Alignment::Center)
            .into(),
            DrawPlacement::Handle(_) => row![
                icon_view(config),
                self.headline_view(config, clock, placement)
            ]
            .spacing(config.theme.spacing.item_gap)
            .align_y(Alignment::Center)
            .into(),
        }
    }

    fn update(
        &mut self,
        message: ClaudeUsageMessage,
        config: &Config,
        clock: Clock,
        _parent_state: Self::ParentState<'_>,
    ) -> NodeAction<ClaudeUsageMessage> {
        match message {
            ClaudeUsageMessage::Models(delivery) => {
                self.models.receive(delivery, clock);
                NodeAction::None
            }
            ClaudeUsageMessage::UsageWindows(message) => self
                .usage_windows
                .update(message, config, clock, &self.state)
                .map(ClaudeUsageMessage::UsageWindows),
            ClaudeUsageMessage::EnterpriseSpend(message) => self
                .enterprise_spend
                .update(message, config, clock, &self.state)
                .map(ClaudeUsageMessage::EnterpriseSpend),
            ClaudeUsageMessage::CcusagePeriods(message) => self
                .ccusage_periods
                .update(message, config, clock, &self.state)
                .map(ClaudeUsageMessage::CcusagePeriods),
            ClaudeUsageMessage::CcusageBlock(message) => self
                .ccusage_block
                .update(message, config, clock, &self.state)
                .map(ClaudeUsageMessage::CcusageBlock),
            ClaudeUsageMessage::MostUsedModel(message) => self
                .most_used_model
                .update(message, config, clock, &self.state)
                .map(ClaudeUsageMessage::MostUsedModel),
            ClaudeUsageMessage::MostUsedSpend(message) => self
                .most_used_spend
                .update(message, config, clock, &self.state)
                .map(ClaudeUsageMessage::MostUsedSpend),
            ClaudeUsageMessage::State(
                message
                @ (NodeStateMessage::Restore(_) | NodeStateMessage::BusConnectionChanged(_)),
            ) => {
                let restored = self.state.update(message.clone());
                NodeAction::Batch(vec![
                    restored,
                    self.forward_to_rows(&message, config, clock),
                ])
            }
            ClaudeUsageMessage::State(message) => {
                let changed = self.state.update(message);
                NodeAction::Batch(vec![
                    changed,
                    self.forward_to_rows(&NodeStateMessage::GroupChanged, config, clock),
                ])
            }
        }
    }

    fn subscription(
        &self,
        config: &Config,
        _parent_state: Self::ParentState<'_>,
    ) -> Subscription<ClaudeUsageMessage> {
        let readers_live = [
            self.most_used_model.state.liveness(&self.state),
            self.most_used_spend.state.liveness(&self.state),
        ]
        .iter()
        .any(|liveness| *liveness != Liveness::Closed);
        let shared_readings = if readers_live {
            source_subscription(ClaudeCcusageModelsSource {
                stored_secret: self.credentials.clone(),
            })
            .map(ClaudeUsageMessage::Models)
        } else {
            Subscription::none()
        };
        Subscription::batch([
            shared_readings,
            self.usage_windows
                .subscription(config, &self.state)
                .map(ClaudeUsageMessage::UsageWindows),
            self.enterprise_spend
                .subscription(config, &self.state)
                .map(ClaudeUsageMessage::EnterpriseSpend),
            self.ccusage_periods
                .subscription(config, &self.state)
                .map(ClaudeUsageMessage::CcusagePeriods),
            self.ccusage_block
                .subscription(config, &self.state)
                .map(ClaudeUsageMessage::CcusageBlock),
        ])
    }
}
