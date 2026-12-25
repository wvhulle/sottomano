use std::marker::PhantomData;

use corredo::engagement::Engagement;
use sottomano_panel_nodes::group_indicators::node_tree::{
    BusLink, CardedNode, NodeValue, ToastingState, WatchSetting,
};
use sottomano_surfaces::{
    background_runtime::background_work::source_subscription,
    hover_cards::hover_card_body::shown_hover_card::{AlertWatch, HoverCard},
};
use sottomano_system_readings::ai_usage_spend::copilot_usage::{
    CopilotCcusageSource, CopilotFreeSource, CopilotMeteredSource,
};

use self::cli_spend::copilot_ccusage_panel_visibility;
mod cli_spend;
mod free_quota;
mod metered_quota;
mod most_used_model;

use corredo::{
    popovers::{MenuItem, MenuRow, MenuRowContent, MenuRowLayout},
    theming::text_color,
};
use iced::{
    Alignment, Element, Subscription,
    widget::{Row, row},
};
use sottomano_panel_nodes::group_indicators::node_tree::{
    DrawPlacement, GroupState, IndicatorState, Liveness, NodeAction, NodeStateMessage, PanelItem,
    PanelNode, PinState, Presence,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{icon_glyph::IconGlyph, simple_icons::SimpleIcon},
    hover_cards::latest_source_value::LatestSourceValue,
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    shell_theme::menu_row_metrics::menu_metrics,
};
use sottomano_system_readings::{
    Source,
    ai_usage_spend::{calendar_spend_forecast::SpendBudget, copilot_usage::CopilotCcusage},
};
use sottomano_toml_config::{Config, secrets::StoredSecret};

use self::{
    cli_spend::{CopilotCliSpend, copilot_ccusage_alert},
    free_quota::{CopilotFreeMessage, CopilotFreeQuota},
    metered_quota::{CopilotMeteredMessage, CopilotMeteredQuota},
};
use crate::services_menu::{
    most_used_model::{
        MOST_USED_MODEL_NAME, MOST_USED_SPEND_NAME, MostUsedModel, MostUsedSpend,
        RankingRowFromParent,
    },
    row_shown,
};

pub struct CopilotUsageGroup {
    pub cli: LatestSourceValue<CopilotCcusageSource>,
    pub metered_quota: CopilotMeteredQuota,
    pub free_quota: CopilotFreeQuota,
    pub cli_spend: CopilotCliSpend,
    pub most_used_model: MostUsedModel<CopilotCcusageSource, 1>,
    pub most_used_spend: MostUsedSpend<CopilotCcusageSource, 1>,
    pub state: GroupState,
}

#[derive(Debug, Clone)]
pub enum CopilotUsageMessage {
    Cli(Result<CopilotCcusage, <CopilotCcusageSource as Source>::SourceError>),
    MeteredQuota(CopilotMeteredMessage),
    FreeQuota(CopilotFreeMessage),
    CliSpend(NodeStateMessage),
    MostUsedModel(NodeStateMessage),
    MostUsedSpend(NodeStateMessage),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for CopilotUsageMessage {
    fn from(message: NodeStateMessage) -> Self {
        CopilotUsageMessage::State(message)
    }
}

fn cli_budget(config: &Config) -> SpendBudget {
    SpendBudget {
        monthly_limit_usd: config.panel_menus.services.copilot_usage.monthly_budget_usd,
    }
}

impl CopilotUsageGroup {
    #[must_use]
    pub fn new(gh_auth_token: StoredSecret) -> Self {
        let state = GroupState::from(IndicatorGroupIdentity::sole(
            IndicatorGroupFamily::CopilotUsage,
        ));
        let row_state = |name| IndicatorState::from(state.row_key(&NodeName::fixed(name)));
        Self {
            cli: LatestSourceValue::default(),
            metered_quota: CopilotMeteredQuota {
                system_bus: BusLink::Connecting,
                metered: LatestSourceValue::keyed_by_secret(&gh_auth_token),
                gh_auth_token: gh_auth_token.clone(),
                state: ToastingState {
                    indicator: row_state(CopilotMeteredSource::NAME),
                    watch: WatchSetting::Unset,
                    default_watch: AlertWatch::Unwatched,
                },
            },
            free_quota: CopilotFreeQuota {
                system_bus: BusLink::Connecting,
                free: LatestSourceValue::keyed_by_secret(&gh_auth_token),
                gh_auth_token,
                state: row_state(CopilotFreeSource::NAME),
            },
            cli_spend: CopilotCliSpend {
                state: ToastingState {
                    indicator: row_state(CopilotCcusageSource::NAME),
                    watch: WatchSetting::Unset,
                    default_watch: AlertWatch::Unwatched,
                },
            },
            most_used_model: MostUsedModel {
                state: row_state(MOST_USED_MODEL_NAME),
                ranked_source: PhantomData,
            },
            most_used_spend: MostUsedSpend {
                state: row_state(MOST_USED_SPEND_NAME),
                ranked_source: PhantomData,
            },
            state,
        }
    }

    fn headline_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: DrawPlacement,
    ) -> Element<'node, CopilotUsageMessage> {
        self.metered_quota
            .view(config, clock, place, (), &self.state)
            .map(CopilotUsageMessage::MeteredQuota)
    }

    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, CopilotUsageMessage>> {
        self.placed_rows(
            config,
            clock,
            DrawPlacement::MenuRow(layout),
            |row_state: &IndicatorState, element| row_state.menu_item(element, &self.state),
        )
    }

    fn placed_rows<'node, Placed>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: DrawPlacement,
        placed: impl Fn(&IndicatorState, Element<'node, CopilotUsageMessage>) -> Placed,
    ) -> Vec<Placed> {
        let ranking_rows = self.model_ranking().into_iter().flat_map(|ranking| {
            let input = RankingRowFromParent {
                ranking,
                source: &self.cli,
            };
            [
                row_shown(
                    place,
                    Presence::Listed,
                    self.most_used_model.state.effective_pin(&self.state),
                )
                .then(|| {
                    placed(
                        &self.most_used_model.state,
                        self.most_used_model
                            .view(config, clock, place, input, &self.state)
                            .map(CopilotUsageMessage::MostUsedModel),
                    )
                }),
                row_shown(
                    place,
                    Presence::Listed,
                    self.most_used_spend.state.effective_pin(&self.state),
                )
                .then(|| {
                    placed(
                        &self.most_used_spend.state,
                        self.most_used_spend
                            .view(config, clock, place, input, &self.state)
                            .map(CopilotUsageMessage::MostUsedSpend),
                    )
                }),
            ]
        });
        [
            row_shown(
                place,
                self.metered_quota.presence(),
                self.metered_quota
                    .state
                    .indicator
                    .effective_pin(&self.state),
            )
            .then(|| {
                placed(
                    &self.metered_quota.state.indicator,
                    self.metered_quota
                        .view(config, clock, place, (), &self.state)
                        .map(CopilotUsageMessage::MeteredQuota),
                )
            }),
            row_shown(
                place,
                self.free_quota.presence(),
                self.free_quota.state.effective_pin(&self.state),
            )
            .then(|| {
                placed(
                    &self.free_quota.state,
                    self.free_quota
                        .view(config, clock, place, (), &self.state)
                        .map(CopilotUsageMessage::FreeQuota),
                )
            }),
            row_shown(
                place,
                self.presence_of_cli_spend(),
                self.cli_spend.state.indicator.effective_pin(&self.state),
            )
            .then(|| {
                placed(
                    &self.cli_spend.state.indicator,
                    self.cli_spend
                        .view(config, clock, place, &self.cli, &self.state)
                        .map(CopilotUsageMessage::CliSpend),
                )
            }),
        ]
        .into_iter()
        .flatten()
        .chain(ranking_rows.flatten())
        .collect()
    }

    fn forward_to_rows(
        &mut self,
        message: &NodeStateMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<CopilotUsageMessage> {
        NodeAction::Batch(vec![
            self.metered_quota
                .update(
                    CopilotMeteredMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(CopilotUsageMessage::MeteredQuota),
            self.free_quota
                .update(
                    CopilotFreeMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(CopilotUsageMessage::FreeQuota),
            self.cli_spend
                .update(message.clone(), config, clock, &self.state)
                .map(CopilotUsageMessage::CliSpend),
            self.most_used_model
                .update(message.clone(), config, clock, &self.state)
                .map(CopilotUsageMessage::MostUsedModel),
            self.most_used_spend
                .update(message.clone(), config, clock, &self.state)
                .map(CopilotUsageMessage::MostUsedSpend),
        ])
    }

    #[must_use]
    pub fn presence_of_cli_spend(&self) -> Presence {
        let cli = &self.cli;
        NodeValue::from(cli).presence(copilot_ccusage_panel_visibility)
    }
}

impl PanelNode for CopilotUsageGroup {
    type Message = CopilotUsageMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, CopilotUsageMessage> {
        fn icon_view<'node>(config: &Config) -> Element<'node, CopilotUsageMessage> {
            IconGlyph::from(SimpleIcon::GitHubCopilot)
                .view(config.theme.font.icon_size_px, text_color)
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
                    .toggles(
                        self.state
                            .toggles(config, [&self.metered_quota.state, &self.cli_spend.state]),
                    ),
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
        message: CopilotUsageMessage,
        config: &Config,
        clock: Clock,
        _parent_state: Self::ParentState<'_>,
    ) -> NodeAction<CopilotUsageMessage> {
        match message {
            CopilotUsageMessage::Cli(delivery) => {
                self.cli.receive(delivery, clock);
                let Some(ccusage) = self.cli.get() else {
                    return NodeAction::None;
                };
                self.cli_spend
                    .state
                    .raised(
                        &copilot_ccusage_alert(ccusage, clock),
                        &self.cli_spend.name(),
                        config,
                        clock,
                        &self.state,
                    )
                    .map(CopilotUsageMessage::CliSpend)
            }
            CopilotUsageMessage::MeteredQuota(message) => self
                .metered_quota
                .update(message, config, clock, &self.state)
                .map(CopilotUsageMessage::MeteredQuota),
            CopilotUsageMessage::FreeQuota(message) => self
                .free_quota
                .update(message, config, clock, &self.state)
                .map(CopilotUsageMessage::FreeQuota),
            CopilotUsageMessage::CliSpend(message) => self
                .cli_spend
                .update(message, config, clock, &self.state)
                .map(CopilotUsageMessage::CliSpend),
            CopilotUsageMessage::MostUsedModel(message) => self
                .most_used_model
                .update(message, config, clock, &self.state)
                .map(CopilotUsageMessage::MostUsedModel),
            CopilotUsageMessage::MostUsedSpend(message) => self
                .most_used_spend
                .update(message, config, clock, &self.state)
                .map(CopilotUsageMessage::MostUsedSpend),
            CopilotUsageMessage::State(
                message
                @ (NodeStateMessage::Restore(_) | NodeStateMessage::BusConnectionChanged(_)),
            ) => {
                let restored = self.state.update(message.clone());
                NodeAction::Batch(vec![
                    restored,
                    self.forward_to_rows(&message, config, clock),
                ])
            }
            CopilotUsageMessage::State(message) => {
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
    ) -> Subscription<CopilotUsageMessage> {
        let readers_live = [
            self.cli_spend.state.liveness(&self.state),
            self.most_used_model.state.liveness(&self.state),
            self.most_used_spend.state.liveness(&self.state),
        ]
        .iter()
        .any(|liveness| *liveness != Liveness::Closed);
        let shared_readings = if readers_live {
            source_subscription(CopilotCcusageSource {
                spend_budget: cli_budget(config),
            })
            .map(CopilotUsageMessage::Cli)
        } else {
            Subscription::none()
        };
        Subscription::batch([
            shared_readings,
            self.metered_quota
                .subscription(config, &self.state)
                .map(CopilotUsageMessage::MeteredQuota),
            self.free_quota
                .subscription(config, &self.state)
                .map(CopilotUsageMessage::FreeQuota),
        ])
    }
}

impl CopilotUsageGroup {
    #[must_use]
    pub fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::CopilotUsage.title())
    }

    #[must_use]
    pub fn card(&self, config: &Config, clock: Clock, row: &NodeName) -> Option<HoverCard> {
        let headline_name = self.metered_quota.name();
        let row = self.state.headline_row(row, &headline_name);
        match row {
            name if *name == self.metered_quota.name() => {
                Some(
                    self.metered_quota
                        .hover_card(config, clock, (), &self.state),
                )
            }
            name if *name == self.free_quota.name() => {
                Some(self.free_quota.hover_card(config, clock, (), &self.state))
            }
            name if *name == self.cli_spend.name() => {
                Some(
                    self.cli_spend
                        .hover_card(config, clock, &self.cli, &self.state),
                )
            }
            name if *name == self.most_used_model.name() => self.model_ranking().map(|ranking| {
                self.most_used_model.hover_card(
                    config,
                    clock,
                    RankingRowFromParent {
                        ranking,
                        source: &self.cli,
                    },
                    &self.state,
                )
            }),
            name if *name == self.most_used_spend.name() => self.model_ranking().map(|ranking| {
                self.most_used_spend.hover_card(
                    config,
                    clock,
                    RankingRowFromParent {
                        ranking,
                        source: &self.cli,
                    },
                    &self.state,
                )
            }),
            _ => None,
        }
    }
}
