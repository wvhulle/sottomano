use std::sync::Arc;

use corredo::{
    data_tables::ColumnHeading,
    popovers::{MenuRow, MenuRowContent},
};
use iced::{Element, Subscription};
use sottomano_panel_nodes::group_indicators::{
    indicator_alert::NodeAlert,
    node_tree::{
        BusLink, CardedNode, DrawPlacement, GroupState, IndicatorState, Liveness, NodeAction,
        NodeStateMessage, NodeValue, PanelItem, PanelNode, Presence,
    },
};
use sottomano_surfaces::{
    background_runtime::{background_work::polled_subscription, clock::Clock},
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{
            Caption, SectionBody, SectionContent, dictionary_table, headed_table,
            shown_hover_card::HoverCard,
        },
        keyed_record_table::TableRecord,
        latest_source_value::LatestSourceValue,
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    localized_text::{amount_text::spend_text, localized_quantities::Quantity},
    shell_theme::{
        engaged_looks::status_glyph, menu_row_metrics::menu_metrics, status_look::StatusLook,
        themed_text::panel_figures,
    },
};
use sottomano_system_readings::{
    Source,
    ai_usage_spend::{
        openrouter_credits::{
            CreditStanding, LimitReset, OpenRouterKeyLimits, OpenRouterStrictBudget,
        },
        spend_money::Money,
    },
    system_protocol_clients::dbus_desktop_buses::{OnBus, SystemBus},
};
use sottomano_toml_config::{Config, secrets::StoredSecret, severity::Severity};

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

pub struct StrictBudget {
    pub budget: LatestSourceValue<OpenRouterStrictBudget>,
    pub management_key: StoredSecret,
    pub state: IndicatorState,
    pub system_bus: BusLink<SystemBus>,
}

#[derive(Debug, Clone)]
pub enum StrictBudgetMessage {
    Budget(Result<Arc<OpenRouterStrictBudget>, <OpenRouterStrictBudget as Source>::SourceError>),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for StrictBudgetMessage {
    fn from(message: NodeStateMessage) -> Self {
        StrictBudgetMessage::State(message)
    }
}

impl StrictBudget {
    pub fn presence(&self) -> Presence {
        match NodeValue::from(&self.budget) {
            NodeValue::Fresh(budget) | NodeValue::Stale(budget) => {
                strict_budget_panel_visibility(budget)
            }
            NodeValue::Missing(cause) => cause.presence(),
            NodeValue::Valueless => Presence::Listed,
        }
    }

    fn status_look(&self) -> StatusLook {
        StatusLook {
            severity: self.budget.get().map_or(Severity::Normal, budget_severity),
            ..StatusLook::default()
        }
    }

    fn value_view<'node>(
        &'node self,
        config: &'node Config,
        look: StatusLook,
    ) -> Element<'node, StrictBudgetMessage> {
        NodeValue::from(&self.budget).view(config, |budget| {
            panel_figures(
                &config.theme.font,
                format!("{} left", spend_text(&budget.tightest_remaining())),
            )
            .style(look.text_style())
            .into()
        })
    }
}

impl PanelNode for StrictBudget {
    type Message = StrictBudgetMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, StrictBudgetMessage> {
        fn icon_view<'node>(
            config: &Config,
            look: StatusLook,
        ) -> Element<'node, StrictBudgetMessage> {
            status_glyph(
                Phosphor::Wallet(Weight::Regular).into(),
                look,
                config.theme.font.icon_size_px,
            )
        }

        let look = self.status_look();
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config, look))
                    .value(self.value_view(config, look))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(icon_view(config, look))
                .value(self.value_view(config, look))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => self.value_view(config, look),
        }
    }

    fn update(
        &mut self,
        message: StrictBudgetMessage,
        config: &Config,
        clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<StrictBudgetMessage> {
        match message {
            StrictBudgetMessage::Budget(delivery) => {
                self.budget.receive_polled(delivery, clock);
                let Some(budget) = self.budget.get() else {
                    return NodeAction::None;
                };
                let alert = NodeAlert::from(budget_severity(budget));
                self.state
                    .raised(&alert, &self.name(), config, clock, parent_state)
            }
            StrictBudgetMessage::State(message) => {
                self.system_bus.adopt(&message);
                self.state.update(message, parent_state)
            }
        }
    }

    fn subscription(
        &self,
        _config: &Config,
        parent_state: Self::ParentState<'_>,
    ) -> Subscription<StrictBudgetMessage> {
        let StoredSecret::Present(management_key) = &self.management_key else {
            return Subscription::none();
        };
        match self.state.liveness(parent_state) {
            Liveness::Closed => Subscription::none(),
            Liveness::Open | Liveness::Shown => self
                .system_bus
                .subscription(|bus| {
                    let subscription_key = management_key.clone();
                    let inputs = subscription_key.clone();
                    polled_subscription::<OpenRouterStrictBudget>(OnBus { bus, inputs })
                        .with(subscription_key)
                })
                .map(|(_management_key, delivery)| StrictBudgetMessage::Budget(delivery)),
        }
    }
}

impl CardedNode for StrictBudget {
    fn name(&self) -> NodeName {
        NodeName::fixed(OpenRouterStrictBudget::NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        self.gestures(config, from_parent).hover_card([
            self.budget.section(strict_budget_section),
            self.budget
                .titled_section("API key limits", |budget_value| {
                    key_limits_section(&OpenRouterKeyLimits::from(budget_value))
                }),
        ])
    }
}
