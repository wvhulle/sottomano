use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::popovers::ControlledValue;
use iced::{Element, Subscription};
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
        hover_card_body::{Caption, SectionBody, SectionContent, dictionary_table, headed_table},
        keyed_record_table::{ColumnHeading, TableRecord},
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
            CreditStanding, LimitReset, OpenRouterKeyLimits, OpenRouterStrictBudget,
            OpenRouterStrictBudgetSource,
        },
        spend_money::Money,
    },
};
use sottomano_toml_config::{Config, secrets::StoredSecret, severity::Severity};

use super::{OpenRouterCreditGroup, OpenRouterCreditInput, OpenRouterIndicatorMessage};

pub fn strict_budget_panel_visibility(budget: &OpenRouterStrictBudget) -> Presence {
    if budget.credits.total.is_positive() || !budget.key_limits.is_empty() {
        Presence::Listed
    } else {
        Presence::Unlisted
    }
}

pub fn strict_budget_section(budget: &OpenRouterStrictBudget) -> SectionBody {
    SectionBody::from(dictionary_table([
        remaining_entry(budget.credits.remaining()),
        LabeledValue::new("Lifetime Purchased", Quantity::spend(budget.credits.total)),
    ]))
}

fn key_limits_section(key_limits: &OpenRouterKeyLimits) -> SectionBody {
    if key_limits.key_limits.is_empty() {
        return SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Paragraph("no API key has a limit".into()),
        };
    }
    SectionBody::from(headed_table(
        [
            ColumnHeading::titled("Limit"),
            ColumnHeading::titled("Remaining"),
            ColumnHeading::titled("Resets"),
        ],
        key_limits.key_limits.iter().map(|key_limit| {
            let remaining_level = if key_limit.remaining.is_positive() {
                Severity::Normal
            } else {
                Severity::Critical
            };
            TableRecord::with_cells(
                key_limit.name.clone(),
                [
                    Quantity::spend(key_limit.limit).into(),
                    Quantity::spend(key_limit.remaining).into(),
                    match key_limit.reset {
                        LimitReset::Daily => "daily",
                        LimitReset::Weekly => "weekly",
                        LimitReset::Monthly => "monthly",
                        LimitReset::Never => "never",
                    }
                    .into(),
                ],
            )
            .level(remaining_level)
        }),
    ))
}

fn remaining_entry(remaining: Money) -> LabeledValue {
    let entry = LabeledValue::new("Remaining", Quantity::spend(remaining));
    if remaining.is_positive() {
        entry
    } else {
        entry.level(Severity::Critical)
    }
}

fn budget_severity(budget: &OpenRouterStrictBudget) -> Severity {
    match budget.credit_standing() {
        CreditStanding::Exhausted => Severity::Critical,
        CreditStanding::Remaining => Severity::Normal,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StrictBudgetSection {
    Credits,
    KeyLimits,
}

pub struct StrictBudget {
    pub state: ChildState,
    pub budget: LatestSourceValue<OpenRouterStrictBudgetSource>,
    pub sections: BTreeMap<StrictBudgetSection, SectionNode<StrictBudget>>,
}

impl From<&StoredSecret> for StrictBudget {
    fn from(stored_secret: &StoredSecret) -> Self {
        Self {
            state: ChildState::default(),
            budget: LatestSourceValue::keyed_by_secret(stored_secret),
            sections: BTreeMap::from([
                (
                    StrictBudgetSection::Credits,
                    SectionNode::<StrictBudget>::listed(
                        OpenRouterStrictBudgetSource::NAME,
                        |node, _input, _config, _clock| node.budget.section(strict_budget_section),
                    ),
                ),
                (
                    StrictBudgetSection::KeyLimits,
                    SectionNode::<StrictBudget>::listed(
                        "API key limits",
                        |node, _input, _config, _clock| {
                            node.budget.section(|budget| {
                                key_limits_section(&OpenRouterKeyLimits::from(budget))
                            })
                        },
                    ),
                ),
            ]),
        }
    }
}

impl StrictBudget {
    fn status_look(&self) -> StatusLook {
        StatusLook {
            severity: self.budget.get().map_or(Severity::Normal, budget_severity),
            ..StatusLook::default()
        }
    }
}

impl Display for StrictBudget {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(OpenRouterStrictBudgetSource::NAME)
    }
}

impl Index<StrictBudgetSection> for StrictBudget {
    type Output = SectionNode<StrictBudget>;

    fn index(&self, section: StrictBudgetSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for StrictBudget {
    type ChildKey = StrictBudgetSection;
    type Child = SectionNode<StrictBudget>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = OpenRouterCreditInput<'parent>;
    type Message = OpenRouterIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = StrictBudgetSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<OpenRouterCreditGroup> for StrictBudget {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, _input: OpenRouterCreditInput<'_>, _clock: Clock) -> Presence {
        NodeValue::from(&self.budget).presence(strict_budget_panel_visibility)
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::Wallet(Weight::Regular).into()
    }

    fn icon<'node>(
        &'node self,
        _input: OpenRouterCreditInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> Element<'node, OpenRouterIndicatorMessage> {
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
        _input: OpenRouterCreditInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> ControlledValue<'node, OpenRouterIndicatorMessage> {
        let look = self
            .state
            .indicator()
            .recovery
            .shown_look(self.status_look(), clock);
        ControlledValue::Uncontrolled(NodeValue::from(&self.budget).view(config, |budget| {
            panel_figures(
                &config.theme.font,
                format!("{} left", spend_text(&budget.tightest_remaining())),
            )
            .style(look.text_style())
            .into()
        }))
    }

    fn update(
        &mut self,
        message: OpenRouterIndicatorMessage,
        _input: OpenRouterCreditInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ChildEvent<OpenRouterIndicatorMessage>> {
        let OpenRouterIndicatorMessage::StrictBudget(delivery) = message else {
            return NodeAction::None;
        };
        self.budget.receive(delivery, clock);
        let Some(reading) = self.budget.get() else {
            return NodeAction::None;
        };
        self.state
            .indicator_mut()
            .observed(budget_severity(reading), config, clock)
    }

    fn subscription(
        &self,
        input: OpenRouterCreditInput<'_>,
        liveness: Liveness,
        _config: &Config,
    ) -> Subscription<OpenRouterIndicatorMessage> {
        let StoredSecret::Present(management_key) = input.management_key else {
            return Subscription::none();
        };
        match liveness {
            Liveness::Closed => Subscription::none(),
            Liveness::Open | Liveness::Shown => input
                .system_bus
                .subscription(|system_bus| {
                    source_subscription(OpenRouterStrictBudgetSource {
                        system_bus,
                        key_file: management_key.clone(),
                    })
                })
                .map(OpenRouterIndicatorMessage::StrictBudget),
        }
    }
}
