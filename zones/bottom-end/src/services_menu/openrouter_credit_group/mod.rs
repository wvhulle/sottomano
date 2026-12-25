use std::marker::PhantomData;

use corredo::engagement::Engagement;
use sottomano_panel_nodes::group_indicators::{
    indicator_alert::ToastBell,
    node_tree::{BusLink, CardedNode},
};
use sottomano_surfaces::{
    background_runtime::background_work::source_subscription,
    hover_cards::hover_card_body::shown_hover_card::AlertWatch,
};
use sottomano_system_readings::{
    ai_usage_spend::{
        openrouter_credits::{OpenRouterSpendSource, OpenRouterStrictBudgetSource},
        openrouter_model_rankings::OpenRouterModelRankingsSource,
    },
    system_protocol_clients::dbus_desktop_buses::SystemBus,
};
mod best_models;
mod credit_spend;
mod group_rows_view;
mod most_used_model;
mod strict_budget;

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
use sottomano_system_readings::{
    Source,
    ai_usage_spend::{
        calendar_spend_forecast::SpendBudget,
        openrouter_credits::{OpenRouterAccount, OpenRouterSpend},
    },
};
use sottomano_toml_config::{Config, secrets::StoredSecret};

use self::{
    best_models::{BestModels, BestModelsMessage},
    credit_spend::{CreditSpend, spend_alert},
    strict_budget::{StrictBudget, StrictBudgetMessage},
};
use crate::services_menu::most_used_model::{
    MOST_USED_MODEL_NAME, MOST_USED_SPEND_NAME, MostUsedModel, MostUsedSpend,
};

pub struct OpenRouterCreditGroup {
    pub spend: LatestSourceValue<OpenRouterSpendSource>,
    pub management_key: StoredSecret,
    pub credit_spend: CreditSpend,
    pub strict_budget: StrictBudget,
    pub best_models: BestModels,
    pub most_used_model: MostUsedModel<OpenRouterSpendSource, 3>,
    pub most_used_spend: MostUsedSpend<OpenRouterSpendSource, 3>,
    pub state: GroupState,
    pub system_bus: BusLink<SystemBus>,
}

#[derive(Debug, Clone)]
pub enum OpenRouterCreditMessage {
    Spend(Result<OpenRouterSpend, <OpenRouterSpendSource as Source>::SourceError>),
    CreditSpend(NodeStateMessage),
    StrictBudget(StrictBudgetMessage),
    BestModels(BestModelsMessage),
    MostUsedModel(NodeStateMessage),
    MostUsedSpend(NodeStateMessage),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for OpenRouterCreditMessage {
    fn from(message: NodeStateMessage) -> Self {
        OpenRouterCreditMessage::State(message)
    }
}

impl OpenRouterCreditGroup {
    #[must_use]
    pub fn new(management_key: StoredSecret) -> Self {
        let state = GroupState::from(IndicatorGroupIdentity::sole(
            IndicatorGroupFamily::OpenRouterCredit,
        ));
        let row_state = |name| IndicatorState::from(state.row_key(&NodeName::fixed(name)));
        Self {
            system_bus: BusLink::Connecting,
            spend: LatestSourceValue::keyed_by_secret(&management_key),
            credit_spend: CreditSpend {
                state: IndicatorState {
                    bell: ToastBell::Present {
                        default_watch: AlertWatch::Unwatched,
                    },
                    ..row_state(OpenRouterSpendSource::NAME)
                },
            },
            strict_budget: StrictBudget {
                system_bus: BusLink::Connecting,
                budget: LatestSourceValue::keyed_by_secret(&management_key),
                management_key: management_key.clone(),
                state: row_state(OpenRouterStrictBudgetSource::NAME),
            },
            best_models: BestModels {
                system_bus: BusLink::Connecting,
                rankings: LatestSourceValue::keyed_by_secret(&management_key),
                management_key: management_key.clone(),
                state: row_state(OpenRouterModelRankingsSource::NAME),
            },
            most_used_model: MostUsedModel {
                state: row_state(MOST_USED_MODEL_NAME),
                ranked_source: PhantomData,
            },
            most_used_spend: MostUsedSpend {
                state: row_state(MOST_USED_SPEND_NAME),
                ranked_source: PhantomData,
            },
            management_key,
            state,
        }
    }

    fn headline_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: DrawPlacement,
    ) -> Element<'node, OpenRouterCreditMessage> {
        self.credit_spend
            .view(config, clock, place, &self.spend, &self.state)
            .map(OpenRouterCreditMessage::CreditSpend)
    }

    fn forward_to_rows(
        &mut self,
        message: &NodeStateMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<OpenRouterCreditMessage> {
        NodeAction::Batch(vec![
            self.credit_spend
                .update(message.clone(), config, clock, &self.state)
                .map(OpenRouterCreditMessage::CreditSpend),
            self.strict_budget
                .update(
                    StrictBudgetMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(OpenRouterCreditMessage::StrictBudget),
            self.best_models
                .update(
                    BestModelsMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(OpenRouterCreditMessage::BestModels),
            self.most_used_model
                .update(message.clone(), config, clock, &self.state)
                .map(OpenRouterCreditMessage::MostUsedModel),
            self.most_used_spend
                .update(message.clone(), config, clock, &self.state)
                .map(OpenRouterCreditMessage::MostUsedSpend),
        ])
    }
}

impl PanelNode for OpenRouterCreditGroup {
    type Message = OpenRouterCreditMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, OpenRouterCreditMessage> {
        fn icon_view<'node>(config: &Config) -> Element<'node, OpenRouterCreditMessage> {
            IconGlyph::from(SimpleIcon::OpenRouter).view(config.theme.font.icon_size_px, text_color)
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
                    .toggles(self.state.toggles(config, [self.credit_spend.state.bell])),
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
        message: OpenRouterCreditMessage,
        config: &Config,
        clock: Clock,
        _parent_state: Self::ParentState<'_>,
    ) -> NodeAction<OpenRouterCreditMessage> {
        match message {
            OpenRouterCreditMessage::Spend(delivery) => {
                self.spend.receive(delivery, clock);
                let Some(spend) = self.spend.get() else {
                    return NodeAction::None;
                };
                self.credit_spend
                    .state
                    .raised(
                        &spend_alert(spend, clock),
                        &self.credit_spend.name(),
                        config,
                        clock,
                        &self.state,
                    )
                    .map(OpenRouterCreditMessage::CreditSpend)
            }
            OpenRouterCreditMessage::CreditSpend(message) => self
                .credit_spend
                .update(message, config, clock, &self.state)
                .map(OpenRouterCreditMessage::CreditSpend),
            OpenRouterCreditMessage::StrictBudget(message) => self
                .strict_budget
                .update(message, config, clock, &self.state)
                .map(OpenRouterCreditMessage::StrictBudget),
            OpenRouterCreditMessage::BestModels(message) => self
                .best_models
                .update(message, config, clock, &self.state)
                .map(OpenRouterCreditMessage::BestModels),
            OpenRouterCreditMessage::MostUsedModel(message) => self
                .most_used_model
                .update(message, config, clock, &self.state)
                .map(OpenRouterCreditMessage::MostUsedModel),
            OpenRouterCreditMessage::MostUsedSpend(message) => self
                .most_used_spend
                .update(message, config, clock, &self.state)
                .map(OpenRouterCreditMessage::MostUsedSpend),
            OpenRouterCreditMessage::State(
                message
                @ (NodeStateMessage::Restore(_) | NodeStateMessage::BusConnectionChanged(_)),
            ) => {
                self.system_bus.adopt(&message);

                let restored = self.state.update(message.clone());
                NodeAction::Batch(vec![
                    restored,
                    self.forward_to_rows(&message, config, clock),
                ])
            }
            OpenRouterCreditMessage::State(message) => {
                self.system_bus.adopt(&message);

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
    ) -> Subscription<OpenRouterCreditMessage> {
        let readers_live = [
            self.credit_spend.state.liveness(&self.state),
            self.most_used_model.state.liveness(&self.state),
            self.most_used_spend.state.liveness(&self.state),
        ]
        .iter()
        .any(|liveness| *liveness != Liveness::Closed);
        let shared_readings = match (readers_live, &self.management_key) {
            (true, StoredSecret::Present(management_key)) => {
                let budget = &config.panel_menus.services.openrouter_credit;
                self.system_bus
                    .subscription(|bus| {
                        source_subscription(OpenRouterSpendSource {
                            system_bus: bus,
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
            (false, _) | (true, StoredSecret::Absent) => Subscription::none(),
        };
        Subscription::batch([
            shared_readings,
            self.strict_budget
                .subscription(config, &self.state)
                .map(OpenRouterCreditMessage::StrictBudget),
            self.best_models
                .subscription(config, &self.state)
                .map(OpenRouterCreditMessage::BestModels),
        ])
    }
}
