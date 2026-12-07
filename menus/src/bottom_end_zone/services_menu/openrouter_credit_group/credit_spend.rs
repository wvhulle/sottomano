use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{Element, widget::Space};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table, hover_card_source_delivery::HoverCard},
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
    SnapshotSource,
    ai_usage_spend::{
        openrouter_credits::{OpenRouterSpend, SpanSpend},
        usage_quota::Quota,
    },
};
use sottomano_toml_config::{Config, severity::Severity};

use crate::{
    bottom_end_zone::services_menu::{
        snapshot_presence,
        spend_forecast_basis::{
            MONTH_HEADING_FORMAT, WEEK_HEADING_FORMAT, monthly_budget_entry,
            spend_forecast_basis_section,
        },
    },
    group_indicators::{
        indicator_alert::NodeAlert,
        node_tree::{
            CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage,
            NodeValue, PanelItem, PanelNode, Presence,
        },
        subscribed_snapshot::SubscribedSnapshot,
    },
};

pub(crate) fn spend_panel_visibility(spend: &OpenRouterSpend) -> Presence {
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

pub(crate) fn spend_alert(spend: &OpenRouterSpend, clock: Clock) -> NodeAlert<NodeStateMessage> {
    NodeAlert::from(spend_severity(spend, clock)).with_quota_windows(spend.quotas(clock.utc()))
}

pub(crate) fn spend_hover_card(spend: &OpenRouterSpend, clock: Clock) -> Vec<Section> {
    let now = clock.local();
    let daily_warning = LabeledValue::new("Daily Warning", Quantity::spend(spend.daily_warning()))
        .level(spend.daily_severity());
    let monthly_budget = monthly_budget_entry(
        &spend.budget,
        &spend.month.models.total(),
        spend.month.projected_cost(now),
    );
    let span_section = |title: String, spent: &SpanSpend, threshold: Option<LabeledValue>| {
        let projected = spent
            .projected_cost(now)
            .map(|cost| LabeledValue::new("Projected Cost", Quantity::spend(cost)));
        Section::new(
            title,
            dictionary_table(
                [
                    Some(LabeledValue::new(
                        "Cost",
                        Quantity::spend(spent.models.total()),
                    )),
                    projected,
                    threshold,
                ]
                .into_iter()
                .flatten(),
            ),
        )
    };
    vec![
        spend_forecast_basis_section([LabeledValue::new("Source", "OpenRouter analytics")]),
        span_section("Today".to_owned(), &spend.today, Some(daily_warning)),
        span_section(
            spend
                .week
                .span
                .since
                .format(WEEK_HEADING_FORMAT)
                .to_string(),
            &spend.week,
            None,
        ),
        span_section(
            spend
                .month
                .span
                .since
                .format(MONTH_HEADING_FORMAT)
                .to_string(),
            &spend.month,
            Some(monthly_budget),
        ),
    ]
}

pub struct CreditSpend {
    pub state: IndicatorState,
}

impl CreditSpend {
    pub fn presence(&self, spend: &SubscribedSnapshot<OpenRouterSpend>) -> Presence {
        snapshot_presence(spend, |_spend| Presence::Listed)
    }
}

impl PanelNode for CreditSpend {
    type Message = NodeStateMessage;
    type FromParent<'parent> = &'parent SubscribedSnapshot<OpenRouterSpend>;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, NodeStateMessage> {
        fn value_view<'node>(
            config: &'node Config,
            spend: &'node SubscribedSnapshot<OpenRouterSpend>,
            look: StatusLook,
        ) -> Element<'node, NodeStateMessage> {
            NodeValue::from(spend).view(config, |spend| {
                let today = spend.today.models.total();
                if today.is_positive() {
                    panel_text(&config.theme.font, format!("{} today", spend_text(&today)))
                        .style(look.text_style())
                        .into()
                } else {
                    Space::new().into()
                }
            })
        }

        fn icon_view<'node>(config: &Config, look: StatusLook) -> Element<'node, NodeStateMessage> {
            status_glyph(
                Phosphor::Coins(Weight::Regular).into(),
                look,
                config.theme.font.icon_size_px,
            )
        }

        let look = StatusLook {
            severity: from_parent
                .get()
                .map_or(Severity::Normal, |spend| spend_severity(spend, clock)),
            ..StatusLook::default()
        };
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config, look))
                    .value(value_view(config, from_parent, look))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(icon_view(config, look))
                .value(value_view(config, from_parent, look))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => value_view(config, from_parent, look),
        }
    }

    fn update(
        &mut self,
        message: NodeStateMessage,
        _config: &Config,
        _clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<NodeStateMessage> {
        self.state.update(message, parent_state)
    }
}

impl CardedNode for CreditSpend {
    fn name(&self) -> NodeName {
        NodeName::fixed(OpenRouterSpend::NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let spend = from_parent;
        let sections = { spend.sections_described_by(|spend| spend_hover_card(spend, clock)) };
        self.gestures(config, from_parent).hover_card(sections)
    }
}
