use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    iter::once,
    ops::Index,
};

use corredo::popovers::ControlledValue;
use iced::{Element, Subscription, widget::Space};
use sottomano_panel_nodes::group_indicators::node_tree::{
    ChildEvent, ChildState, IndicatorNode, Liveness, NodeAction, NodeValue, Presence, SectionNode,
    panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Caption, SectionBody, SectionContent, dictionary_table},
        latest_source_value::LatestSourceValue,
        value_cells::{LabeledValue, ValueCell},
    },
    localized_text::{amount_text::spend_text, localized_quantities::Quantity},
    shell_theme::{
        engaged_looks::status_glyph, status_look::StatusLook, themed_text::panel_figures,
    },
};
use sottomano_system_readings::{
    Source,
    ai_usage_spend::{
        calendar_spend_forecast::SpendBudget,
        ccusage_cli_reports::active_block_report::BlockProjection,
        claude_usage::{ClaudeCcusageBlock, ClaudeCcusageBlockSource, ClaudeLocalLogs},
    },
};
use sottomano_toml_config::{Config, secrets::StoredSecret, severity::Severity};

use super::{ClaudeIndicatorMessage, ClaudeUsageGroup, ClaudeUsageInput};
use crate::services_menu::spend_to_level::level_from_cost;

pub(super) fn claude_local_logs(config: &Config, credentials: &StoredSecret) -> ClaudeLocalLogs {
    ClaudeLocalLogs {
        budget: SpendBudget {
            monthly_limit_usd: config.panel_menus.services.claude_usage.monthly_budget_usd,
        },
        credentials: credentials.clone(),
    }
}

fn block_presence(block: &ClaudeCcusageBlock) -> Presence {
    match block {
        ClaudeCcusageBlock::Active(_) => Presence::Listed,
        ClaudeCcusageBlock::NoActiveBlock => Presence::Unlisted,
    }
}

fn block_severity(block: &ClaudeCcusageBlock) -> Severity {
    match block {
        ClaudeCcusageBlock::Active(active) => level_from_cost(&active.cost),
        ClaudeCcusageBlock::NoActiveBlock => Severity::Normal,
    }
}

#[must_use]
pub fn claude_ccusage_block_section(block: &ClaudeCcusageBlock, clock: Clock) -> SectionBody {
    let ClaudeCcusageBlock::Active(active) = block else {
        return SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Paragraph("no active 5-hour block".into()),
        };
    };
    let projection_rows = match active.projection {
        BlockProjection::Projected {
            cost_per_hour,
            token_rate,
            projected_cost,
            projected_tokens,
        } => vec![
            LabeledValue::new("Burn Rate", format!("{cost_per_hour}/h")),
            LabeledValue::new("Token Rate", Quantity::token_rate(token_rate)),
            LabeledValue::new("Projected Cost", Quantity::spend(projected_cost)),
            LabeledValue::new("Projected Tokens", Quantity::tokens(projected_tokens)),
        ],
        BlockProjection::Unprojected => Vec::new(),
    };
    SectionBody {
        caption: Caption::Captioned(
            "Estimated by ccusage from local Claude Code logs at API list prices.".into(),
        ),
        content: SectionContent::Table(dictionary_table(
            [
                LabeledValue::new("Cost", Quantity::spend(active.cost)),
                LabeledValue::new("Tokens", Quantity::tokens(active.tokens.total_tokens())),
            ]
            .into_iter()
            .chain(projection_rows)
            .chain(once(LabeledValue::new(
                "Ends In",
                ValueCell::duration(active.ends_at - clock.utc()),
            ))),
        )),
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CcusageBlockSection {
    ActiveBlock,
}

pub struct CcusageBlock {
    pub state: ChildState,
    pub block: LatestSourceValue<ClaudeCcusageBlockSource>,
    pub sections: BTreeMap<CcusageBlockSection, SectionNode<CcusageBlock>>,
}

impl Default for CcusageBlock {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            block: LatestSourceValue::default(),
            sections: BTreeMap::from([(
                CcusageBlockSection::ActiveBlock,
                SectionNode::<CcusageBlock>::listed(
                    ClaudeCcusageBlockSource::NAME,
                    |node, _input, _config, clock| {
                        node.block
                            .section(|block| claude_ccusage_block_section(block, clock))
                    },
                ),
            )]),
        }
    }
}

impl CcusageBlock {
    fn status_look(&self) -> StatusLook {
        StatusLook {
            severity: self.block.get().map_or(Severity::Normal, block_severity),
            ..StatusLook::default()
        }
    }
}

impl Display for CcusageBlock {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(ClaudeCcusageBlockSource::NAME)
    }
}

impl Index<CcusageBlockSection> for CcusageBlock {
    type Output = SectionNode<CcusageBlock>;

    fn index(&self, section: CcusageBlockSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for CcusageBlock {
    type ChildKey = CcusageBlockSection;
    type Child = SectionNode<CcusageBlock>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = ClaudeUsageInput<'parent>;
    type Message = ClaudeIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = CcusageBlockSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<ClaudeUsageGroup> for CcusageBlock {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, _input: ClaudeUsageInput<'_>, _clock: Clock) -> Presence {
        NodeValue::from(&self.block).presence(block_presence)
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::Timer(Weight::Regular).into()
    }

    fn icon<'node>(
        &'node self,
        _input: ClaudeUsageInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> Element<'node, ClaudeIndicatorMessage> {
        status_glyph(
            self.node_glyph(),
            self.state
                .indicator()
                .recovery
                .shown_look(self.status_look(), clock),
            config.theme.font.icon_size_px,
        )
    }

    fn value<'node>(
        &'node self,
        _input: ClaudeUsageInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> ControlledValue<'node, ClaudeIndicatorMessage> {
        let look = self
            .state
            .indicator()
            .recovery
            .shown_look(self.status_look(), clock);
        ControlledValue::Uncontrolled(NodeValue::from(&self.block).view(config, |reading| {
            match reading {
                ClaudeCcusageBlock::Active(active) => panel_figures(
                    &config.theme.font,
                    format!("{} block", spend_text(&active.cost)),
                )
                .style(look.text_style())
                .into(),
                ClaudeCcusageBlock::NoActiveBlock => Space::new().into(),
            }
        }))
    }

    fn update(
        &mut self,
        message: ClaudeIndicatorMessage,
        _input: ClaudeUsageInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ChildEvent<ClaudeIndicatorMessage>> {
        let ClaudeIndicatorMessage::CcusageBlock(delivery) = message else {
            return NodeAction::None;
        };
        self.block.receive(delivery, clock);
        let Some(reading) = self.block.get() else {
            return NodeAction::None;
        };
        self.state
            .indicator_mut()
            .observed(block_severity(reading), config, clock)
    }

    fn subscription(
        &self,
        input: ClaudeUsageInput<'_>,
        liveness: Liveness,
        config: &Config,
    ) -> Subscription<ClaudeIndicatorMessage> {
        match liveness {
            Liveness::Closed => Subscription::none(),
            Liveness::Open | Liveness::Shown => source_subscription(ClaudeCcusageBlockSource {
                logs: claude_local_logs(config, input.credentials),
            })
            .map(ClaudeIndicatorMessage::CcusageBlock),
        }
    }
}
