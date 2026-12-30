use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::popovers::ControlledValue;
use iced::Element;
use rust_decimal::Decimal;
use sottomano_panel_nodes::group_indicators::{
    indicator_alert::NodeAlert,
    node_tree::{
        ChildEvent, ChildState, IndicatorNode, NodeAction, NodeValue, Presence, SectionNode,
        panel_node::PanelNode,
    },
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Caption, SectionBody, SectionContent, dictionary_table},
        latest_source_value::LatestSourceValue,
        value_cells::LabeledValue,
    },
    localized_text::{amount_text::spend_text, localized_quantities::Quantity},
    shell_theme::{
        engaged_looks::status_glyph, status_look::StatusLook, themed_text::panel_figures,
    },
};
use sottomano_system_readings::{
    Source,
    ai_usage_spend::{
        ccusage_cli_reports::UsageActivity,
        copilot_usage::{CopilotCcusage, CopilotCcusageSource},
        spend_money::usd,
        usage_quota::Quota,
    },
};
use sottomano_toml_config::{Config, severity::Severity};

use super::{CopilotIndicatorMessage, CopilotUsageGroup, CopilotUsageInput};
use crate::services_menu::{
    spend_forecast_basis::MONTH_HEADING_FORMAT, spend_to_level::level_from_cost,
    token_breakdown_rows::token_breakdown_rows,
};

pub fn copilot_ccusage_panel_visibility(ccusage: &CopilotCcusage) -> Presence {
    if ccusage.period.usage.activity() == UsageActivity::Active {
        Presence::Listed
    } else {
        Presence::Unlisted
    }
}

fn ccusage_severity(ccusage: &CopilotCcusage, clock: Clock) -> Severity {
    Quota::worst_severity(&ccusage.quotas(clock.utc()))
        .unwrap_or_else(|| level_from_cost(&ccusage.period.usage.cost))
}

pub fn copilot_ccusage_section(ccusage: &CopilotCcusage) -> SectionBody {
    let usage = &ccusage.period.usage;
    SectionBody {
        caption: Caption::Captioned(format!(
            "{}, from ccusage over local CLI session data",
            ccusage.period.span.since.format(MONTH_HEADING_FORMAT)
        )),
        content: SectionContent::Table(dictionary_table(
            [
                LabeledValue::new("Plan", "copilot-cli"),
                LabeledValue::new(
                    "Monthly Budget",
                    Quantity::spend(usd(Decimal::from(ccusage.budget.monthly_limit_usd))),
                ),
                LabeledValue::new("Cost", Quantity::spend(usage.cost)),
            ]
            .into_iter()
            .chain(token_breakdown_rows(usage.tokens))
            .chain([LabeledValue::new("Models", usage.models.to_string())]),
        )),
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CopilotCliSection {
    MonthlyUsage,
}

pub struct CopilotCliSpend {
    pub state: ChildState,
    pub sections: BTreeMap<CopilotCliSection, SectionNode<CopilotCliSpend>>,
}

impl Default for CopilotCliSpend {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::from([(
                CopilotCliSection::MonthlyUsage,
                SectionNode::<CopilotCliSpend>::listed(
                    CopilotCcusageSource::NAME,
                    |_node, input, _config, _clock| input.cli.section(copilot_ccusage_section),
                ),
            )]),
        }
    }
}

fn ccusage_look(latest: &LatestSourceValue<CopilotCcusageSource>, clock: Clock) -> StatusLook {
    StatusLook {
        severity: latest
            .get()
            .map_or(Severity::Normal, |reading| ccusage_severity(reading, clock)),
        ..StatusLook::default()
    }
}

impl Display for CopilotCliSpend {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(CopilotCcusageSource::NAME)
    }
}

impl Index<CopilotCliSection> for CopilotCliSpend {
    type Output = SectionNode<CopilotCliSpend>;

    fn index(&self, section: CopilotCliSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for CopilotCliSpend {
    type ChildKey = CopilotCliSection;
    type Child = SectionNode<CopilotCliSpend>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = CopilotUsageInput<'parent>;
    type Message = CopilotIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = CopilotCliSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<CopilotUsageGroup> for CopilotCliSpend {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, input: CopilotUsageInput<'_>, _clock: Clock) -> Presence {
        NodeValue::from(input.cli).presence(copilot_ccusage_panel_visibility)
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::TerminalWindow(Weight::Regular).into()
    }

    fn icon<'node>(
        &'node self,
        input: CopilotUsageInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> Element<'node, CopilotIndicatorMessage> {
        status_glyph(
            self.node_glyph(),
            self.state
                .indicator()
                .recovery
                .shown_look(ccusage_look(input.cli, clock), clock),
            config.theme.font.icon_size_px,
        )
    }

    fn value<'node>(
        &'node self,
        input: CopilotUsageInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> ControlledValue<'node, CopilotIndicatorMessage> {
        let look = self
            .state
            .indicator()
            .recovery
            .shown_look(ccusage_look(input.cli, clock), clock);
        ControlledValue::Uncontrolled(NodeValue::from(input.cli).view(config, |ccusage| {
            panel_figures(
                &config.theme.font,
                if ccusage.period.usage.cost.is_positive() {
                    format!("{} cli", spend_text(&ccusage.period.usage.cost))
                } else {
                    "cli".to_owned()
                },
            )
            .style(look.text_style())
            .into()
        }))
    }

    fn reading_changed(
        &mut self,
        input: CopilotUsageInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ChildEvent<CopilotIndicatorMessage>> {
        let Some(reading) = input.cli.get() else {
            return NodeAction::None;
        };
        self.state.raised(
            NodeAlert::quota_pace(
                ccusage_severity(reading, clock),
                reading.quotas(clock.utc()),
            ),
            self.to_string(),
            config,
            clock,
            input.group_state,
        )
    }
}
