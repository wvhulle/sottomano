use std::path::PathBuf;

use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{Element, Subscription};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{
            Section, SectionTitle, dictionary_table, hover_card_source_delivery::HoverCard,
        },
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    localized_text::{amount_text::spend_text, localized_quantities::Quantity},
    shell_theme::{
        engaged_looks::status_glyph, menu_row_metrics::menu_metrics, status_look::StatusLook,
        themed_text::panel_text,
    },
};
use sottomano_system_readings::{
    SnapshotFetch, SnapshotSource,
    ai_usage_spend::{
        openrouter_credits::{CreditStanding, KeyLimit, LimitReset, OpenRouterStrictBudget},
        spend_money::Money,
    },
    system_protocol_clients::dbus_desktop_buses::{OnBus, SystemBus},
};
use sottomano_toml_config::{Config, secrets::StoredSecret, severity::Severity};

use crate::group_indicators::{
    indicator_alert::NodeAlert,
    node_tree::{
        BusLink, CardedNode, DrawPlacement, GroupState, IndicatorState, Liveness, NodeAction,
        NodeStateMessage, NodeValue, PanelItem, PanelNode, Presence,
    },
    subscribed_snapshot::SubscribedSnapshot,
};

pub(crate) fn strict_budget_panel_visibility(budget: &OpenRouterStrictBudget) -> Presence {
    if budget.credits.total.is_positive() || !budget.key_limits.is_empty() {
        Presence::Listed
    } else {
        Presence::Unlisted
    }
}

pub(crate) fn strict_budget_hover_card(budget: &OpenRouterStrictBudget) -> Vec<Section> {
    [Section::new(
        "Credits",
        dictionary_table([
            remaining_entry(budget.credits.remaining()),
            LabeledValue::new("Lifetime Purchased", Quantity::spend(budget.credits.total)),
        ]),
    )]
    .into_iter()
    .chain(budget.key_limits.iter().map(key_limit_section))
    .collect()
}

fn key_limit_section(key_limit: &KeyLimit) -> Section {
    let mut limit_rows = vec![
        LabeledValue::new("Limit", Quantity::spend(key_limit.limit)),
        remaining_entry(key_limit.remaining),
    ];
    match key_limit.reset {
        LimitReset::Daily => limit_rows.push(LabeledValue::new("Resets", "daily")),
        LimitReset::Weekly => limit_rows.push(LabeledValue::new("Resets", "weekly")),
        LimitReset::Monthly => limit_rows.push(LabeledValue::new("Resets", "monthly")),
        LimitReset::Never => {}
    }
    Section::new(
        SectionTitle::captioned(key_limit.name.as_str(), "API key limit"),
        dictionary_table(limit_rows),
    )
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
    pub budget: SubscribedSnapshot<OpenRouterStrictBudget>,
    pub management_key: StoredSecret,
    pub state: IndicatorState,
    pub system_bus: BusLink<SystemBus>,
}

#[derive(Debug, Clone)]
pub enum StrictBudgetMessage {
    Budget(SnapshotFetch<OpenRouterStrictBudget>),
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
            panel_text(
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
                self.budget.receive(delivery, clock);
                let Some(budget) = self.budget.get() else {
                    return NodeAction::None;
                };
                let alert = NodeAlert::from(budget_severity(budget));
                self.state
                    .raised(alert, &self.name(), config, clock, parent_state)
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
                .keyed_snapshot_subscription::<OpenRouterStrictBudget, PathBuf>(
                    management_key.clone(),
                    |bus, inputs| OnBus { bus, inputs },
                )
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
        let sections = { self.budget.sections_described_by(strict_budget_hover_card) };
        self.gestures(config, from_parent).hover_card(sections)
    }
}
