use corredo::popovers::{MenuItem, MenuRowLayout};
use iced::Element;
use sottomano_surfaces::{background_runtime::clock::Clock, indicator_group_identity::NodeName};
use sottomano_toml_config::Config;

use super::{OpenRouterCreditGroup, OpenRouterCreditMessage, OpenRouterSpendInput};
use crate::{
    bottom_end_zone::services_menu::{most_used_model::RankingRowInput, row_shown},
    group_indicators::node_tree::{IndicatorState, NodeCard, NodePlace, PanelNode, Presence},
};

impl OpenRouterCreditGroup {
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, OpenRouterCreditMessage>> {
        self.placed_rows(
            config,
            clock,
            NodePlace::MenuRow(layout),
            IndicatorState::menu_item,
        )
    }

    pub(super) fn placed_rows<'node, Placed>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: NodePlace,
        placed: impl Fn(&IndicatorState, Element<'node, OpenRouterCreditMessage>) -> Placed,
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
                            .map(OpenRouterCreditMessage::MostUsedModel),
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
                            .map(OpenRouterCreditMessage::MostUsedSpend),
                    )
                }),
            ]
        });
        [
            row_shown(
                place,
                self.credit_spend.presence(&self.spend),
                self.credit_spend.state.effective_pin(),
            )
            .then(|| {
                placed(
                    &self.credit_spend.state,
                    self.headline_view(config, clock, place),
                )
            }),
            row_shown(
                place,
                self.strict_budget.presence(),
                self.strict_budget.state.effective_pin(),
            )
            .then(|| {
                placed(
                    &self.strict_budget.state,
                    self.strict_budget
                        .view(config, clock, place)
                        .map(OpenRouterCreditMessage::StrictBudget),
                )
            }),
            row_shown(
                place,
                self.best_models.presence(),
                self.best_models.state.effective_pin(),
            )
            .then(|| {
                placed(
                    &self.best_models.state,
                    self.best_models
                        .view(config, clock, place)
                        .map(OpenRouterCreditMessage::BestModels),
                )
            }),
        ]
        .into_iter()
        .flatten()
        .chain(ranking_rows.flatten())
        .collect()
    }

    #[must_use]
    pub fn card(&self, row: &NodeName, config: &Config, clock: Clock) -> NodeCard {
        let headline_name = self.credit_spend.name();
        let row = self.state.headline_row(row, &headline_name);
        match row {
            name if *name == self.credit_spend.name() => NodeCard::described(
                self.credit_spend.sections(&self.spend, clock),
                &self.credit_spend.gestures(
                    config,
                    OpenRouterSpendInput {
                        spend: &self.spend,
                        place: NodePlace::PanelItem,
                    },
                ),
            ),
            name if *name == self.strict_budget.name() => NodeCard::described(
                self.strict_budget.sections(),
                &self.strict_budget.gestures(config, NodePlace::PanelItem),
            ),
            name if *name == self.best_models.name() => NodeCard::described(
                self.best_models.sections(),
                &self.best_models.gestures(config, NodePlace::PanelItem),
            ),
            name if *name == self.most_used_model.name() => self
                .model_ranking()
                .map(|ranking| {
                    NodeCard::described(
                        self.most_used_model.sections(ranking, &self.spend),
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
                        self.most_used_spend.sections(ranking, &self.spend),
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
