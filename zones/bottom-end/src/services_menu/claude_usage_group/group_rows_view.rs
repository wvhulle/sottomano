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

use super::{ClaudeUsageGroup, ClaudeUsageMessage};
use crate::services_menu::{most_used_model::RankingRowFromParent, row_shown};

impl ClaudeUsageGroup {
    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, ClaudeUsageMessage>> {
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
        placed: impl Fn(&IndicatorState, Element<'node, ClaudeUsageMessage>) -> Placed,
    ) -> Vec<Placed> {
        let model_row = self
            .model_ranking()
            .filter(|_ranking| {
                row_shown(
                    place,
                    Presence::Listed,
                    self.most_used_model.state.effective_pin(&self.state),
                )
            })
            .map(|ranking| {
                placed(
                    &self.most_used_model.state,
                    self.most_used_model
                        .view(
                            config,
                            clock,
                            place,
                            RankingRowFromParent {
                                ranking,
                                source: &self.models,
                            },
                            &self.state,
                        )
                        .map(ClaudeUsageMessage::MostUsedModel),
                )
            });
        let billed_row = self
            .billed_model_ranking()
            .filter(|_ranking| {
                row_shown(
                    place,
                    Presence::Listed,
                    self.most_used_spend.state.effective_pin(&self.state),
                )
            })
            .map(|ranking| {
                placed(
                    &self.most_used_spend.state,
                    self.most_used_spend
                        .view(
                            config,
                            clock,
                            place,
                            RankingRowFromParent {
                                ranking,
                                source: &self.models,
                            },
                            &self.state,
                        )
                        .map(ClaudeUsageMessage::MostUsedSpend),
                )
            });
        [
            row_shown(
                place,
                self.usage_windows.presence(),
                self.usage_windows
                    .state
                    .indicator
                    .effective_pin(&self.state),
            )
            .then(|| {
                placed(
                    &self.usage_windows.state.indicator,
                    self.usage_windows
                        .view(config, clock, place, (), &self.state)
                        .map(ClaudeUsageMessage::UsageWindows),
                )
            }),
            row_shown(
                place,
                self.enterprise_spend.presence(),
                self.enterprise_spend
                    .state
                    .indicator
                    .effective_pin(&self.state),
            )
            .then(|| {
                placed(
                    &self.enterprise_spend.state.indicator,
                    self.enterprise_spend
                        .view(config, clock, place, (), &self.state)
                        .map(ClaudeUsageMessage::EnterpriseSpend),
                )
            }),
            row_shown(
                place,
                self.ccusage_periods.presence(),
                self.ccusage_periods
                    .state
                    .indicator
                    .effective_pin(&self.state),
            )
            .then(|| {
                placed(
                    &self.ccusage_periods.state.indicator,
                    self.ccusage_periods
                        .view(config, clock, place, (), &self.state)
                        .map(ClaudeUsageMessage::CcusagePeriods),
                )
            }),
            row_shown(
                place,
                self.ccusage_block.presence(),
                self.ccusage_block.state.effective_pin(&self.state),
            )
            .then(|| {
                placed(
                    &self.ccusage_block.state,
                    self.ccusage_block
                        .view(config, clock, place, (), &self.state)
                        .map(ClaudeUsageMessage::CcusageBlock),
                )
            }),
            model_row,
            billed_row,
        ]
        .into_iter()
        .flatten()
        .collect()
    }
}

impl ClaudeUsageGroup {
    #[must_use]
    pub fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::ClaudeUsage.title())
    }

    #[must_use]
    pub fn card(&self, config: &Config, clock: Clock, row: &NodeName) -> Option<HoverCard> {
        let headline_name = self.usage_windows.name();
        let row = self.state.headline_row(row, &headline_name);
        match row {
            name if *name == self.usage_windows.name() => {
                Some(
                    self.usage_windows
                        .hover_card(config, clock, (), &self.state),
                )
            }
            name if *name == self.enterprise_spend.name() => Some(
                self.enterprise_spend
                    .hover_card(config, clock, (), &self.state),
            ),
            name if *name == self.ccusage_periods.name() => {
                Some(
                    self.ccusage_periods
                        .hover_card(config, clock, (), &self.state),
                )
            }
            name if *name == self.ccusage_block.name() => {
                Some(
                    self.ccusage_block
                        .hover_card(config, clock, (), &self.state),
                )
            }
            name if *name == self.most_used_model.name() => self.model_ranking().map(|ranking| {
                self.most_used_model.hover_card(
                    config,
                    clock,
                    RankingRowFromParent {
                        ranking,
                        source: &self.models,
                    },
                    &self.state,
                )
            }),
            name if *name == self.most_used_spend.name() => {
                self.billed_model_ranking().map(|ranking| {
                    self.most_used_spend.hover_card(
                        config,
                        clock,
                        RankingRowFromParent {
                            ranking,
                            source: &self.models,
                        },
                        &self.state,
                    )
                })
            }
            _ => None,
        }
    }
}
