use corredo::popovers::{MenuItem, MenuRowLayout};
use iced::Element;
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardedNode, DrawPlacement, IndicatorState, PanelNode, Presence,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::hover_card_body::shown_hover_card::HoverCard,
    indicator_group_key::{IndicatorGroupFamily, NodeName},
};
use sottomano_toml_config::Config;

use super::{OpenRouterCreditGroup, OpenRouterCreditMessage};
use crate::services_menu::{
    most_used_model::RankingRowFromParent, openrouter_credit_group::CreditSpend, row_shown,
};

impl OpenRouterCreditGroup {
    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, OpenRouterCreditMessage>> {
        self.placed_rows(
            config,
            clock,
            DrawPlacement::IndicatorRow(layout),
            |row_state: &IndicatorState, element| row_state.menu_item(element, &self.state),
        )
    }

    pub(super) fn placed_rows<'node, Placed>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: DrawPlacement,
        placed: impl Fn(&IndicatorState, Element<'node, OpenRouterCreditMessage>) -> Placed,
    ) -> Vec<Placed> {
        let ranking_rows = self.model_ranking().into_iter().flat_map(|ranking| {
            let input = RankingRowFromParent {
                ranking,
                source: &self.spend,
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
                            .map(OpenRouterCreditMessage::MostUsedModel),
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
                            .map(OpenRouterCreditMessage::MostUsedSpend),
                    )
                }),
            ]
        });
        [
            row_shown(
                place,
                CreditSpend::presence(&self.spend),
                self.credit_spend.state.indicator.effective_pin(&self.state),
            )
            .then(|| {
                placed(
                    &self.credit_spend.state.indicator,
                    self.headline_view(config, clock, place),
                )
            }),
            row_shown(
                place,
                self.strict_budget.presence(),
                self.strict_budget.state.effective_pin(&self.state),
            )
            .then(|| {
                placed(
                    &self.strict_budget.state,
                    self.strict_budget
                        .view(config, clock, place, (), &self.state)
                        .map(OpenRouterCreditMessage::StrictBudget),
                )
            }),
            row_shown(
                place,
                self.best_models.presence(),
                self.best_models.state.effective_pin(&self.state),
            )
            .then(|| {
                placed(
                    &self.best_models.state,
                    self.best_models
                        .view(config, clock, place, (), &self.state)
                        .map(OpenRouterCreditMessage::BestModels),
                )
            }),
        ]
        .into_iter()
        .flatten()
        .chain(ranking_rows.flatten())
        .collect()
    }
}

impl OpenRouterCreditGroup {
    #[must_use]
    pub fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::OpenRouterCredit.title())
    }

    #[must_use]
    pub fn card(&self, config: &Config, clock: Clock, row: &NodeName) -> Option<HoverCard> {
        let headline_name = self.credit_spend.name();
        let row = self.state.headline_row(row, &headline_name);
        match row {
            name if *name == self.credit_spend.name() => {
                Some(
                    self.credit_spend
                        .hover_card(config, clock, &self.spend, &self.state),
                )
            }
            name if *name == self.strict_budget.name() => {
                Some(
                    self.strict_budget
                        .hover_card(config, clock, (), &self.state),
                )
            }
            name if *name == self.best_models.name() => {
                Some(self.best_models.hover_card(config, clock, (), &self.state))
            }
            name if *name == self.most_used_model.name() => self.model_ranking().map(|ranking| {
                self.most_used_model.hover_card(
                    config,
                    clock,
                    RankingRowFromParent {
                        ranking,
                        source: &self.spend,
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
                        source: &self.spend,
                    },
                    &self.state,
                )
            }),
            _ => None,
        }
    }
}
