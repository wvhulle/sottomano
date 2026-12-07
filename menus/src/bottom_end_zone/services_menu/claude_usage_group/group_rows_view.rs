use corredo::popovers::{MenuItem, MenuRowLayout};
use iced::Element;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    indicator_group_identity::{IndicatorGroupFamily, NodeName},
};
use sottomano_toml_config::Config;

use super::{ClaudeUsageGroup, ClaudeUsageMessage};
use crate::{
    bottom_end_zone::services_menu::{most_used_model::RankingRowInput, row_shown},
    group_indicators::node_tree::{
        HoverCarded, IndicatorState, NodeCard, NodePlace, PanelNode, Presence,
    },
};

impl ClaudeUsageGroup {
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, ClaudeUsageMessage>> {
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
        placed: impl Fn(&IndicatorState, Element<'node, ClaudeUsageMessage>) -> Placed,
    ) -> Vec<Placed> {
        let model_row = self
            .model_ranking()
            .filter(|_ranking| {
                row_shown(
                    place,
                    Presence::Listed,
                    self.most_used_model.state.effective_pin(),
                )
            })
            .map(|ranking| {
                placed(
                    &self.most_used_model.state,
                    self.most_used_model
                        .view(config, clock, RankingRowInput { ranking, place })
                        .map(ClaudeUsageMessage::MostUsedModel),
                )
            });
        let billed_row = self
            .billed_model_ranking()
            .filter(|_ranking| {
                row_shown(
                    place,
                    Presence::Listed,
                    self.most_used_spend.state.effective_pin(),
                )
            })
            .map(|ranking| {
                placed(
                    &self.most_used_spend.state,
                    self.most_used_spend
                        .view(config, clock, RankingRowInput { ranking, place })
                        .map(ClaudeUsageMessage::MostUsedSpend),
                )
            });
        [
            row_shown(
                place,
                self.usage_windows.presence(),
                self.usage_windows.state.effective_pin(),
            )
            .then(|| {
                placed(
                    &self.usage_windows.state,
                    self.usage_windows
                        .view(config, clock, place)
                        .map(ClaudeUsageMessage::UsageWindows),
                )
            }),
            row_shown(
                place,
                self.enterprise_spend.presence(),
                self.enterprise_spend.state.effective_pin(),
            )
            .then(|| {
                placed(
                    &self.enterprise_spend.state,
                    self.enterprise_spend
                        .view(config, clock, place)
                        .map(ClaudeUsageMessage::EnterpriseSpend),
                )
            }),
            row_shown(
                place,
                self.ccusage_periods.presence(),
                self.ccusage_periods.state.effective_pin(),
            )
            .then(|| {
                placed(
                    &self.ccusage_periods.state,
                    self.ccusage_periods
                        .view(config, clock, place)
                        .map(ClaudeUsageMessage::CcusagePeriods),
                )
            }),
            row_shown(
                place,
                self.ccusage_block.presence(),
                self.ccusage_block.state.effective_pin(),
            )
            .then(|| {
                placed(
                    &self.ccusage_block.state,
                    self.ccusage_block
                        .view(config, clock, place)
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

impl HoverCarded for ClaudeUsageGroup {
    type CardInput<'input> = &'input NodeName;

    fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::ClaudeUsage.title())
    }

    fn card<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        row: &'node NodeName,
    ) -> NodeCard {
        let headline_name = self.usage_windows.name();
        let row = self.state.headline_row(row, &headline_name);
        match row {
            name if *name == self.usage_windows.name() => {
                self.usage_windows.card(config, clock, NodePlace::PanelItem)
            }
            name if *name == self.enterprise_spend.name() => {
                self.enterprise_spend
                    .card(config, clock, NodePlace::PanelItem)
            }
            name if *name == self.ccusage_periods.name() => {
                self.ccusage_periods
                    .card(config, clock, NodePlace::PanelItem)
            }
            name if *name == self.ccusage_block.name() => {
                self.ccusage_block.card(config, clock, NodePlace::PanelItem)
            }
            name if *name == self.most_used_model.name() => self
                .model_ranking()
                .map(|ranking| {
                    NodeCard::described(
                        self.most_used_model.sections(ranking, &self.models),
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
                .billed_model_ranking()
                .map(|ranking| {
                    NodeCard::described(
                        self.most_used_spend.sections(ranking, &self.models),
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
