use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::NodeName,
    localized_text::{amount_text::spend_text, localized_quantities::Quantity},
};
use sottomano_system_readings::{
    SnapshotSource,
    ai_usage_spend::{ccusage_cli_reports::BlockProjection, claude_usage::ClaudeCcusageBlock},
};
use sottomano_toml_config::{Config, severity::Severity};

use super::{ClaudeLocalSource, ClaudeUsageGroup, ClaudeUsageInteraction, ClaudeUsageMessage};
use crate::{
    group_indicators::{
        indicator_alert::IndicatorAlert,
        indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutLabel},
        panel_node::{Held, Indicator, PanelNode, Presence, Refresh},
    },
    panel_menus::services_menu::spend_to_level::level_from_cost,
};

pub fn claude_ccusage_block_hover_card(block: &ClaudeCcusageBlock, clock: Clock) -> Vec<Section> {
    let source = Section::new(
        "Cost Estimate",
        dictionary_table([
            LabeledValue::new("Source", "ccusage, local Claude Code logs"),
            LabeledValue::new("Cost Basis", "API list prices"),
        ]),
    );
    let ClaudeCcusageBlock::Active(active) = block else {
        return vec![source];
    };
    let mut block_rows = vec![LabeledValue::new("Cost", Quantity::spend(active.cost))];
    if let BlockProjection::Projected {
        cost_per_hour,
        projected_cost,
    } = active.projection
    {
        block_rows.push(LabeledValue::new("Burn Rate", format!("{cost_per_hour}/h")));
        block_rows.push(LabeledValue::new(
            "Projected Cost",
            Quantity::spend(projected_cost),
        ));
    }
    block_rows.push(LabeledValue::new(
        "Ends In",
        ValueCell::duration(active.ends_at - clock.utc()),
    ));
    vec![
        source,
        Section::new("Active 5-Hour Block", dictionary_table(block_rows)),
    ]
}

pub struct ClaudeCcusageBlockNode<'model> {
    pub group: &'model ClaudeUsageGroup,
}

impl<'model> PanelNode<'model> for ClaudeCcusageBlockNode<'model> {
    type Message = ClaudeUsageMessage;
    type Interaction = ClaudeUsageInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed(ClaudeCcusageBlock::NAME)
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::Timer(Weight::Regular).into())
    }

    fn children(&self, _config: &'model Config, clock: Clock) -> Vec<Section> {
        self.group
            .ccusage_block
            .sections_described_by(|snapshot| claude_ccusage_block_hover_card(snapshot, clock))
    }
}

impl<'model> Indicator<'model> for ClaudeCcusageBlockNode<'model> {
    type Reading = ClaudeCcusageBlock;

    fn reading(&self) -> Held<'model, ClaudeCcusageBlock> {
        Held::from(&self.group.ccusage_block)
    }

    fn listed(&self, block: &'model ClaudeCcusageBlock) -> Presence {
        match block {
            ClaudeCcusageBlock::Active(_) => Presence::Listed,
            ClaudeCcusageBlock::NoActiveBlock => Presence::Unlisted,
        }
    }

    fn readout(
        &self,
        block: &'model ClaudeCcusageBlock,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        IndicatorReadout {
            label: match block {
                ClaudeCcusageBlock::Active(active) => {
                    ReadoutLabel::Labeled(format!("{} block", spend_text(&active.cost)))
                }
                ClaudeCcusageBlock::NoActiveBlock => ReadoutLabel::Unlabeled,
            },
            ..IndicatorReadout::default()
        }
    }

    fn alert(
        &self,
        block: &'model ClaudeCcusageBlock,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorAlert {
        IndicatorAlert::of_severity(
            ClaudeCcusageBlock::NAME,
            match block {
                ClaudeCcusageBlock::Active(active) => level_from_cost(&active.cost),
                ClaudeCcusageBlock::NoActiveBlock => Severity::Normal,
            },
        )
    }

    fn refresh(&self, _config: &Config) -> Refresh<ClaudeUsageMessage, ClaudeUsageInteraction> {
        Refresh::Interaction(ClaudeUsageInteraction::Refresh(
            ClaudeLocalSource::CcusageBlock,
        ))
    }
}
