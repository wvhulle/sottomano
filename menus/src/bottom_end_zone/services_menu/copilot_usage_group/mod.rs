use corredo::engagement::Engagement;
use sottomano_surfaces::background_runtime::background_work::snapshot_subscription;

use self::cli_spend::copilot_ccusage_panel_visibility;
use crate::group_indicators::node_tree::{BusLink, HoverCarded, NodeValue, PlacedReading};
mod cli_spend;
mod free_quota;
mod metered_quota;
mod most_used_model;

use corredo::{
    popovers::{MenuItem, MenuRow, MenuRowContent, MenuRowEmphasis, MenuRowLayout},
    theming::text_color,
};
use iced::{
    Alignment, Element, Subscription,
    widget::{Row, row},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{icon_glyph::IconGlyph, simple_icons::SimpleIcon},
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    shell_theme::menu_row_metrics::menu_metrics,
};
use sottomano_system_readings::{
    SnapshotFetch, SnapshotSource,
    ai_usage_spend::{
        calendar_spend_forecast::SpendBudget,
        copilot_usage::{CopilotCcusage, CopilotFree, CopilotMetered},
    },
};
use sottomano_toml_config::{Config, secrets::StoredSecret};

use self::{
    cli_spend::{CopilotCliSpend, copilot_ccusage_alert},
    free_quota::{CopilotFreeMessage, CopilotFreeQuota},
    metered_quota::{CopilotMeteredMessage, CopilotMeteredQuota},
};
use crate::{
    bottom_end_zone::services_menu::{
        most_used_model::{
            MOST_USED_MODEL_NAME, MOST_USED_SPEND_NAME, MostUsedModel, MostUsedSpend,
            RankingRowInput,
        },
        row_shown,
    },
    group_indicators::{
        node_tree::{
            AlertDeclaration, GroupState, IndicatorState, Liveness, NodeAction, NodeCard,
            NodePlace, NodeStateMessage, PanelItem, PanelNode, PinState, Presence,
        },
        subscribed_snapshot::SubscribedSnapshot,
    },
};

pub struct CopilotUsageGroup {
    pub cli: SubscribedSnapshot<CopilotCcusage>,
    pub metered_quota: CopilotMeteredQuota,
    pub free_quota: CopilotFreeQuota,
    pub cli_spend: CopilotCliSpend,
    pub most_used_model: MostUsedModel<1>,
    pub most_used_spend: MostUsedSpend<1>,
    pub state: GroupState,
}

#[derive(Debug, Clone)]
pub enum CopilotUsageMessage {
    Cli(SnapshotFetch<CopilotCcusage>),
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
        let state = GroupState {
            alerting: AlertDeclaration::Declared,
            ..GroupState::from(IndicatorGroupIdentity::sole(
                IndicatorGroupFamily::CopilotUsage,
            ))
        };
        let row_state = |name| IndicatorState::from(state.row_key(NodeName::fixed(name)));
        Self {
            cli: SubscribedSnapshot::default(),
            metered_quota: CopilotMeteredQuota {
                system_bus: BusLink::Disconnected,
                metered: SubscribedSnapshot::default(),
                gh_auth_token: gh_auth_token.clone(),
                state: IndicatorState {
                    alerting: AlertDeclaration::Declared,
                    ..row_state(CopilotMetered::NAME)
                },
            },
            free_quota: CopilotFreeQuota {
                system_bus: BusLink::Disconnected,
                free: SubscribedSnapshot::default(),
                gh_auth_token,
                state: row_state(CopilotFree::NAME),
            },
            cli_spend: CopilotCliSpend {
                state: IndicatorState {
                    alerting: AlertDeclaration::Declared,
                    ..row_state(CopilotCcusage::NAME)
                },
            },
            most_used_model: MostUsedModel {
                state: row_state(MOST_USED_MODEL_NAME),
            },
            most_used_spend: MostUsedSpend {
                state: row_state(MOST_USED_SPEND_NAME),
            },
            state,
        }
    }

    fn headline_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: NodePlace,
    ) -> Element<'node, CopilotUsageMessage> {
        self.metered_quota
            .view(config, clock, place)
            .map(CopilotUsageMessage::MeteredQuota)
    }

    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, CopilotUsageMessage>> {
        self.placed_rows(
            config,
            clock,
            NodePlace::MenuRow(layout),
            IndicatorState::menu_item,
        )
    }

    fn placed_rows<'node, Placed>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: NodePlace,
        placed: impl Fn(&IndicatorState, Element<'node, CopilotUsageMessage>) -> Placed,
    ) -> Vec<Placed> {
        let ranking_rows = self.model_ranking().into_iter().flat_map(|ranking| {
            let input = RankingRowInput { ranking, place };
            [
                row_shown(
                    place,
                    Presence::Listed,
                    self.most_used_model.state.effective_pin(),
                )
                .then(|| {
                    placed(
                        &self.most_used_model.state,
                        self.most_used_model
                            .view(config, clock, input)
                            .map(CopilotUsageMessage::MostUsedModel),
                    )
                }),
                row_shown(
                    place,
                    Presence::Listed,
                    self.most_used_spend.state.effective_pin(),
                )
                .then(|| {
                    placed(
                        &self.most_used_spend.state,
                        self.most_used_spend
                            .view(config, clock, input)
                            .map(CopilotUsageMessage::MostUsedSpend),
                    )
                }),
            ]
        });
        [
            row_shown(
                place,
                self.metered_quota.presence(),
                self.metered_quota.state.effective_pin(),
            )
            .then(|| {
                placed(
                    &self.metered_quota.state,
                    self.metered_quota
                        .view(config, clock, place)
                        .map(CopilotUsageMessage::MeteredQuota),
                )
            }),
            row_shown(
                place,
                self.free_quota.presence(),
                self.free_quota.state.effective_pin(),
            )
            .then(|| {
                placed(
                    &self.free_quota.state,
                    self.free_quota
                        .view(config, clock, place)
                        .map(CopilotUsageMessage::FreeQuota),
                )
            }),
            row_shown(
                place,
                self.presence_of_cli_spend(),
                self.cli_spend.state.effective_pin(),
            )
            .then(|| {
                placed(
                    &self.cli_spend.state,
                    self.cli_spend
                        .view(
                            config,
                            clock,
                            PlacedReading {
                                reading: &self.cli,
                                place,
                            },
                        )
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
                .update(CopilotMeteredMessage::State(message.clone()), config, clock)
                .map(CopilotUsageMessage::MeteredQuota),
            self.free_quota
                .update(CopilotFreeMessage::State(message.clone()), config, clock)
                .map(CopilotUsageMessage::FreeQuota),
            self.cli_spend
                .update(message.clone(), config, clock)
                .map(CopilotUsageMessage::CliSpend),
            self.most_used_model
                .update(message.clone(), config, clock)
                .map(CopilotUsageMessage::MostUsedModel),
            self.most_used_spend
                .update(message.clone(), config, clock)
                .map(CopilotUsageMessage::MostUsedSpend),
        ])
    }

    pub(crate) fn presence_of_cli_spend(&self) -> Presence {
        let cli = &self.cli;
        match NodeValue::from(cli) {
            NodeValue::Fresh(ccusage) | NodeValue::Stale(ccusage) => {
                copilot_ccusage_panel_visibility(ccusage)
            }
            NodeValue::Missing(cause) => cause.presence,
            NodeValue::Valueless => Presence::Listed,
        }
    }
}

impl PanelNode for CopilotUsageGroup {
    type Message = CopilotUsageMessage;
    type Input<'input> = NodePlace;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: NodePlace,
    ) -> Element<'node, CopilotUsageMessage> {
        fn icon_view<'node>(config: &Config) -> Element<'node, CopilotUsageMessage> {
            IconGlyph::from(SimpleIcon::GitHubCopilot)
                .view(config.theme.font.icon_size_px, text_color)
        }

        match place {
            NodePlace::MenuHeader(layout) | NodePlace::MenuRow(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config))
                    .value(self.headline_view(
                        config,
                        clock,
                        NodePlace::Handle(Engagement::default()),
                    ))
                    .toggles(self.state.toggles(config, MenuRowEmphasis::Plain)),
            )
            .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => Row::with_children(
                (self.state.pin == PinState::Pinned)
                    .then(|| {
                        PanelItem::new(self.view(
                            config,
                            clock,
                            NodePlace::Handle(Engagement::default()),
                        ))
                        .group_view(&self.state, config)
                    })
                    .into_iter()
                    .chain(self.placed_rows(
                        config,
                        clock,
                        NodePlace::PanelItem,
                        |_row_state, element| element,
                    )),
            )
            .align_y(Alignment::Center)
            .into(),
            NodePlace::Handle(_) => {
                row![icon_view(config), self.headline_view(config, clock, place)]
                    .spacing(config.theme.spacing.item_gap)
                    .align_y(Alignment::Center)
                    .into()
            }
        }
    }

    fn update(
        &mut self,
        message: CopilotUsageMessage,
        config: &Config,
        clock: Clock,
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
                        copilot_ccusage_alert(ccusage, clock),
                        &self.cli_spend.name(),
                        config,
                        clock,
                    )
                    .map(CopilotUsageMessage::CliSpend)
            }
            CopilotUsageMessage::MeteredQuota(message) => self
                .metered_quota
                .update(message, config, clock)
                .map(CopilotUsageMessage::MeteredQuota),
            CopilotUsageMessage::FreeQuota(message) => self
                .free_quota
                .update(message, config, clock)
                .map(CopilotUsageMessage::FreeQuota),
            CopilotUsageMessage::CliSpend(message) => self
                .cli_spend
                .update(message, config, clock)
                .map(CopilotUsageMessage::CliSpend),
            CopilotUsageMessage::MostUsedModel(message) => self
                .most_used_model
                .update(message, config, clock)
                .map(CopilotUsageMessage::MostUsedModel),
            CopilotUsageMessage::MostUsedSpend(message) => self
                .most_used_spend
                .update(message, config, clock)
                .map(CopilotUsageMessage::MostUsedSpend),
            CopilotUsageMessage::State(
                message @ (NodeStateMessage::Restore(_) | NodeStateMessage::Buses(_)),
            ) => {
                let restored = self.state.update(message.clone());
                NodeAction::Batch(vec![
                    restored,
                    self.forward_to_rows(&message, config, clock),
                ])
            }
            CopilotUsageMessage::State(message) => {
                let changed = self.state.update(message);
                let inherit = NodeStateMessage::Inherit(self.state.setting());
                NodeAction::Batch(vec![changed, self.forward_to_rows(&inherit, config, clock)])
            }
        }
    }

    fn subscription(&self, config: &Config) -> Subscription<CopilotUsageMessage> {
        let readers_live = [
            self.cli_spend.state.liveness(),
            self.most_used_model.state.liveness(),
            self.most_used_spend.state.liveness(),
        ]
        .iter()
        .any(|liveness| *liveness != Liveness::Closed);
        let shared_readings = if readers_live {
            snapshot_subscription::<CopilotCcusage>(cli_budget(config))
                .map(CopilotUsageMessage::Cli)
        } else {
            Subscription::none()
        };
        Subscription::batch([
            shared_readings,
            self.metered_quota
                .subscription(config)
                .map(CopilotUsageMessage::MeteredQuota),
            self.free_quota
                .subscription(config)
                .map(CopilotUsageMessage::FreeQuota),
        ])
    }
}

impl HoverCarded for CopilotUsageGroup {
    type CardInput<'input> = &'input NodeName;

    fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::CopilotUsage.title())
    }

    fn card<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        row: &'node NodeName,
    ) -> NodeCard {
        let headline_name = self.metered_quota.name();
        let row = self.state.headline_row(row, &headline_name);
        match row {
            name if *name == self.metered_quota.name() => {
                self.metered_quota.card(config, clock, NodePlace::PanelItem)
            }
            name if *name == self.free_quota.name() => {
                self.free_quota.card(config, clock, NodePlace::PanelItem)
            }
            name if *name == self.cli_spend.name() => self.cli_spend.card(
                config,
                clock,
                PlacedReading {
                    reading: &self.cli,
                    place: NodePlace::PanelItem,
                },
            ),
            name if *name == self.most_used_model.name() => self
                .model_ranking()
                .map(|ranking| {
                    NodeCard::described(
                        self.most_used_model.sections(ranking, &self.cli),
                        &self.most_used_model.gestures(
                            config,
                            RankingRowInput {
                                ranking,
                                place: NodePlace::PanelItem,
                            },
                        ),
                    )
                })
                .unwrap_or_default(),
            name if *name == self.most_used_spend.name() => self
                .model_ranking()
                .map(|ranking| {
                    NodeCard::described(
                        self.most_used_spend.sections(ranking, &self.cli),
                        &self.most_used_spend.gestures(
                            config,
                            RankingRowInput {
                                ranking,
                                place: NodePlace::PanelItem,
                            },
                        ),
                    )
                })
                .unwrap_or_default(),
            _ => NodeCard::default(),
        }
    }
}
