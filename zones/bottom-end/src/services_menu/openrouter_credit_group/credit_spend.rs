use std::iter::once;

use chrono::{DateTime, Local};
use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{Element, widget::Space};
use sottomano_panel_nodes::group_indicators::{
    indicator_alert::NodeAlert,
    node_tree::{
        CardedNode, DrawPlacement, GroupState, NodeAction, NodeStateMessage, NodeValue, PanelItem,
        PanelNode, Presence, ToastingState,
    },
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{
            Caption, Section, SectionBody, dictionary_table, shown_hover_card::HoverCard,
        },
        latest_source_value::LatestSourceValue,
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    localized_text::{amount_text::spend_text, localized_quantities::Quantity},
    shell_theme::{
        alert_recovery::ShownLook, engaged_looks::status_glyph, menu_row_metrics::menu_metrics,
        status_look::StatusLook, themed_text::panel_figures,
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

pub fn spend_alert(spend: &OpenRouterSpend, clock: Clock) -> NodeAlert<NodeStateMessage> {
    NodeAlert::quota_pace(spend_severity(spend, clock), spend.quotas(clock.utc()))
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

pub fn spend_sections(
    spend: &LatestSourceValue<OpenRouterSpendSource>,
    clock: Clock,
) -> [Section; 3] {
    let now = clock.local();
    [
        spend.titled_section("Spend today", |spend_value| {
            let today = &OpenRouterSpendToday::from(spend_value);
            SectionBody {
                caption: Caption::Captioned(
                    "From OpenRouter analytics; projected at the cost per hour so far.".into(),
                ),
                ..span_section(
                    &today.spend,
                    now,
                    [
                        LabeledValue::new("Daily Warning", Quantity::spend(today.daily_warning))
                            .level(today.daily_severity),
                    ],
                )
            }
        }),
        spend.titled_section("Spend this week", |spend_value| {
            let week = &OpenRouterSpendThisWeek::from(spend_value);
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
        }),
        spend.titled_section("Spend this month", |spend_value| {
            let month = &OpenRouterSpendThisMonth::from(spend_value);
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
                        once(month.spend.models.total()).chain(month.spend.projected_cost(now)),
                    )],
                )
            }
        }),
    ]
}

pub struct CreditSpend {
    pub state: ToastingState,
}

impl CreditSpend {
    pub fn presence(spend: &LatestSourceValue<OpenRouterSpendSource>) -> Presence {
        NodeValue::from(spend).presence(|_spend| Presence::Listed)
    }
}

impl PanelNode for CreditSpend {
    type Message = NodeStateMessage;
    type FromParent<'parent> = &'parent LatestSourceValue<OpenRouterSpendSource>;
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
            spend: &'node LatestSourceValue<OpenRouterSpendSource>,
            look: ShownLook,
        ) -> Element<'node, NodeStateMessage> {
            NodeValue::from(spend).view(config, |spend| {
                let today = spend.today.models.total();
                if today.is_positive() {
                    panel_figures(&config.theme.font, format!("{} today", spend_text(&today)))
                        .style(look.text_style())
                        .into()
                } else {
                    Space::new().into()
                }
            })
        }

        fn icon_view<'node>(config: &Config, look: ShownLook) -> Element<'node, NodeStateMessage> {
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
        let look = self.state.indicator.recovery.shown_look(look, clock);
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
                .view(&self.state.indicator, parent_state, config),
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
        NodeName::fixed(OpenRouterSpendSource::NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let spend = from_parent;
        self.gestures(config, from_parent)
            .hover_card(spend_sections(spend, clock))
    }
}
