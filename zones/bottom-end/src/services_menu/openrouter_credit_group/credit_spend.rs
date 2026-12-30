use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    iter::once,
    ops::Index,
};

use chrono::{DateTime, Local};
use corredo::popovers::ControlledValue;
use iced::{Element, widget::Space};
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
        hover_card_body::{Caption, SectionBody, dictionary_table},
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
        openrouter_credits::{
            OpenRouterSpend, OpenRouterSpendSource, OpenRouterSpendThisMonth,
            OpenRouterSpendThisWeek, OpenRouterSpendToday, SpanSpend,
        },
        usage_quota::Quota,
    },
};
use sottomano_toml_config::{Config, severity::Severity};

use super::{OpenRouterCreditGroup, OpenRouterCreditInput, OpenRouterIndicatorMessage};
use crate::services_menu::spend_forecast_basis::{
    MONTH_HEADING_FORMAT, WEEK_HEADING_FORMAT, monthly_budget_entry,
};

pub fn spend_panel_visibility(spend: &OpenRouterSpend) -> Presence {
    if spend.month.models.total().is_positive() {
        Presence::Listed
    } else {
        Presence::Unlisted
    }
}

fn spend_severity(spend: &OpenRouterSpend, clock: Clock) -> Severity {
    Quota::worst_severity(&spend.quotas(clock.utc())).map_or(spend.daily_severity(), |monthly| {
        monthly.max(spend.daily_severity())
    })
}

fn span_section(
    spent: &SpanSpend,
    now: DateTime<Local>,
    threshold_rows: impl IntoIterator<Item = LabeledValue>,
) -> SectionBody {
    let projected = spent
        .projected_cost(now)
        .map(|cost| LabeledValue::new("Projected Cost", Quantity::spend(cost)));
    SectionBody::from(dictionary_table(
        once(LabeledValue::new(
            "Cost",
            Quantity::spend(spent.models.total()),
        ))
        .chain(projected)
        .chain(threshold_rows),
    ))
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CreditSpendSection {
    Today,
    ThisWeek,
    ThisMonth,
}

pub struct CreditSpend {
    pub state: ChildState,
    pub sections: BTreeMap<CreditSpendSection, SectionNode<CreditSpend>>,
}

impl Default for CreditSpend {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::from([
                (
                    CreditSpendSection::Today,
                    SectionNode::<CreditSpend>::listed(
                        "Spend today",
                        |_node, input, _config, clock| {
                            input.spend.section(|reading| {
                                let now = clock.local();
                                let today = OpenRouterSpendToday::from(reading);
                                SectionBody {
                                    caption: Caption::Captioned(
                                        "From OpenRouter analytics; projected at the cost per \
                                         hour so far."
                                            .into(),
                                    ),
                                    ..span_section(
                                        &today.spend,
                                        now,
                                        [LabeledValue::new(
                                            "Daily Warning",
                                            Quantity::spend(today.daily_warning),
                                        )
                                        .level(today.daily_severity)],
                                    )
                                }
                            })
                        },
                    ),
                ),
                (
                    CreditSpendSection::ThisWeek,
                    SectionNode::<CreditSpend>::listed(
                        "Spend this week",
                        |_node, input, _config, clock| {
                            input.spend.section(|reading| {
                                let now = clock.local();
                                let week = OpenRouterSpendThisWeek::from(reading);
                                SectionBody {
                                    caption: Caption::Captioned(
                                        week.spend
                                            .span
                                            .since
                                            .format(WEEK_HEADING_FORMAT)
                                            .to_string(),
                                    ),
                                    ..span_section(&week.spend, now, [])
                                }
                            })
                        },
                    ),
                ),
                (
                    CreditSpendSection::ThisMonth,
                    SectionNode::<CreditSpend>::listed(
                        "Spend this month",
                        |_node, input, _config, clock| {
                            input.spend.section(|reading| {
                                let now = clock.local();
                                let month = OpenRouterSpendThisMonth::from(reading);
                                SectionBody {
                                    caption: Caption::Captioned(
                                        month
                                            .spend
                                            .span
                                            .since
                                            .format(MONTH_HEADING_FORMAT)
                                            .to_string(),
                                    ),
                                    ..span_section(
                                        &month.spend,
                                        now,
                                        [monthly_budget_entry(
                                            &month.budget,
                                            once(month.spend.models.total())
                                                .chain(month.spend.projected_cost(now)),
                                        )],
                                    )
                                }
                            })
                        },
                    ),
                ),
            ]),
        }
    }
}

fn spend_look(latest: &LatestSourceValue<OpenRouterSpendSource>, clock: Clock) -> StatusLook {
    StatusLook {
        severity: latest
            .get()
            .map_or(Severity::Normal, |reading| spend_severity(reading, clock)),
        ..StatusLook::default()
    }
}

impl Display for CreditSpend {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(OpenRouterSpendSource::NAME)
    }
}

impl Index<CreditSpendSection> for CreditSpend {
    type Output = SectionNode<CreditSpend>;

    fn index(&self, section: CreditSpendSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for CreditSpend {
    type ChildKey = CreditSpendSection;
    type Child = SectionNode<CreditSpend>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = OpenRouterCreditInput<'parent>;
    type Message = OpenRouterIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = CreditSpendSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<OpenRouterCreditGroup> for CreditSpend {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, input: OpenRouterCreditInput<'_>, _clock: Clock) -> Presence {
        NodeValue::from(input.spend).presence(|_spend| Presence::Listed)
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::Coins(Weight::Regular).into()
    }

    fn icon<'node>(
        &'node self,
        input: OpenRouterCreditInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> Element<'node, OpenRouterIndicatorMessage> {
        status_glyph(
            self.node_glyph(),
            self.state
                .indicator()
                .recovery
                .shown_look(spend_look(input.spend, clock), clock),
            config.theme.font.icon_size_px,
        )
    }

    fn value<'node>(
        &'node self,
        input: OpenRouterCreditInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> ControlledValue<'node, OpenRouterIndicatorMessage> {
        let look = self
            .state
            .indicator()
            .recovery
            .shown_look(spend_look(input.spend, clock), clock);
        ControlledValue::Uncontrolled(NodeValue::from(input.spend).view(config, |spend| {
            let today = spend.today.models.total();
            if today.is_positive() {
                panel_figures(&config.theme.font, format!("{} today", spend_text(&today)))
                    .style(look.text_style())
                    .into()
            } else {
                Space::new().into()
            }
        }))
    }

    fn reading_changed(
        &mut self,
        input: OpenRouterCreditInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ChildEvent<OpenRouterIndicatorMessage>> {
        let Some(reading) = input.spend.get() else {
            return NodeAction::None;
        };
        self.state.raised(
            NodeAlert::quota_pace(spend_severity(reading, clock), reading.quotas(clock.utc())),
            self.to_string(),
            config,
            clock,
            input.group_state,
        )
    }
}
