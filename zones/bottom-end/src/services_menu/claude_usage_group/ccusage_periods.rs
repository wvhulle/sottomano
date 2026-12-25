use std::iter::once;

use chrono::{DateTime, Local};
use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{Element, Subscription};
use sottomano_panel_nodes::group_indicators::{
    indicator_alert::NodeAlert,
    node_tree::{
        CardedNode, DrawPlacement, GroupState, Liveness, NodeAction, NodeStateMessage, NodeValue,
        PanelItem, PanelNode, Presence, ToastingState,
    },
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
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
        ccusage_cli_reports::Period,
        claude_usage::{
            ClaudeCcusagePeriods, ClaudeCcusagePeriodsSource, ClaudeSpendThisMonth,
            ClaudeSpendThisWeek, ClaudeSpendToday,
        },
        usage_quota::Quota,
    },
};
use sottomano_toml_config::{Config, secrets::StoredSecret, severity::Severity};

use super::ccusage_block::claude_local_logs;
use crate::services_menu::{
    spend_forecast_basis::{MONTH_HEADING_FORMAT, WEEK_HEADING_FORMAT, monthly_budget_entry},
    spend_to_level::level_from_cost,
    token_breakdown_rows::token_breakdown_rows,
};

fn periods_severity(periods: &ClaudeCcusagePeriods, clock: Clock) -> Severity {
    Quota::worst_severity(&periods.quotas(clock.utc()))
        .unwrap_or_else(|| level_from_cost(&periods.recent.today.usage.cost))
}

fn period_section(
    period: &Period,
    now: DateTime<Local>,
    threshold_rows: impl IntoIterator<Item = LabeledValue>,
) -> SectionBody {
    let projected = period
        .projected_cost(now)
        .map(|cost| LabeledValue::new("Projected Cost", Quantity::spend(cost)));
    SectionBody::from(dictionary_table(
        once(LabeledValue::new(
            "Cost",
            Quantity::spend(period.usage.cost),
        ))
        .chain(projected)
        .chain(threshold_rows)
        .chain(token_breakdown_rows(period.usage.tokens))
        .chain([LabeledValue::new("Models", period.usage.models.to_string())]),
    ))
}

fn spend_sections(
    periods: &LatestSourceValue<ClaudeCcusagePeriodsSource>,
    clock: Clock,
) -> [Section; 3] {
    let now = clock.local();
    [
        periods.titled_section("Spend today", |periods_value| {
            let today = &ClaudeSpendToday::from(periods_value);
            SectionBody {
                caption: Caption::Captioned(
                    "Estimated by ccusage from local Claude Code logs at API list prices; \
                     projected at the cost per hour so far."
                        .into(),
                ),
                ..period_section(&today.period, now, [])
            }
        }),
        periods.titled_section("Spend this week", |periods_value| {
            let week = &ClaudeSpendThisWeek::from(periods_value);
            SectionBody {
                caption: Caption::Captioned(
                    week.period
                        .span
                        .since
                        .format(WEEK_HEADING_FORMAT)
                        .to_string(),
                ),
                ..period_section(&week.period, now, [])
            }
        }),
        periods.titled_section("Spend this month", |periods_value| {
            let month = &ClaudeSpendThisMonth::from(periods_value);
            SectionBody {
                caption: Caption::Captioned(
                    month
                        .period
                        .span
                        .since
                        .format(MONTH_HEADING_FORMAT)
                        .to_string(),
                ),
                ..period_section(
                    &month.period,
                    now,
                    [monthly_budget_entry(
                        &month.budget,
                        once(month.period.usage.cost).chain(month.period.projected_cost(now)),
                    )],
                )
            }
        }),
    ]
}

pub struct CcusagePeriodsRow {
    pub periods: LatestSourceValue<ClaudeCcusagePeriodsSource>,
    pub credentials: StoredSecret,
    pub state: ToastingState,
}

#[derive(Debug, Clone)]
pub enum CcusagePeriodsMessage {
    Delivered(Result<ClaudeCcusagePeriods, <ClaudeCcusagePeriodsSource as Source>::SourceError>),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for CcusagePeriodsMessage {
    fn from(message: NodeStateMessage) -> Self {
        CcusagePeriodsMessage::State(message)
    }
}

impl CcusagePeriodsRow {
    fn status_look(&self, clock: Clock) -> StatusLook {
        StatusLook {
            severity: self
                .periods
                .get()
                .map_or(Severity::Normal, |reading| periods_severity(reading, clock)),
            ..StatusLook::default()
        }
    }

    #[must_use]
    pub fn presence(&self) -> Presence {
        NodeValue::from(&self.periods).presence(|_periods| Presence::Listed)
    }

    fn value_view<'node>(
        &'node self,
        config: &'node Config,
        look: ShownLook,
    ) -> Element<'node, CcusagePeriodsMessage> {
        NodeValue::from(&self.periods).view(config, |reading| {
            panel_figures(
                &config.theme.font,
                format!("{} today", spend_text(&reading.recent.today.usage.cost)),
            )
            .style(look.text_style())
            .into()
        })
    }
}

impl PanelNode for CcusagePeriodsRow {
    type Message = CcusagePeriodsMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, CcusagePeriodsMessage> {
        fn icon_view<'node>(
            config: &Config,
            look: ShownLook,
        ) -> Element<'node, CcusagePeriodsMessage> {
            status_glyph(
                Phosphor::CalendarDots(Weight::Regular).into(),
                look,
                config.theme.font.icon_size_px,
            )
        }

        let look = self
            .state
            .indicator
            .recovery
            .shown_look(self.status_look(clock), clock);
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
                .view(&self.state.indicator, parent_state, config),
            DrawPlacement::Handle(_) => self.value_view(config, look),
        }
    }

    fn update(
        &mut self,
        message: CcusagePeriodsMessage,
        config: &Config,
        clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<CcusagePeriodsMessage> {
        match message {
            CcusagePeriodsMessage::Delivered(delivery) => {
                self.periods.receive(delivery, clock);
                let Some(reading) = self.periods.get() else {
                    return NodeAction::None;
                };
                let alert = {
                    NodeAlert::quota_pace(
                        periods_severity(reading, clock),
                        reading.quotas(clock.utc()),
                    )
                };
                self.state
                    .raised(&alert, &self.name(), config, clock, parent_state)
            }
            CcusagePeriodsMessage::State(message) => self.state.update(message, parent_state),
        }
    }

    fn subscription(
        &self,
        config: &Config,
        parent_state: Self::ParentState<'_>,
    ) -> Subscription<CcusagePeriodsMessage> {
        match self.state.liveness(parent_state) {
            Liveness::Closed => Subscription::none(),
            Liveness::Open | Liveness::Shown => source_subscription(ClaudeCcusagePeriodsSource {
                logs: claude_local_logs(config, &self.credentials),
            })
            .map(CcusagePeriodsMessage::Delivered),
        }
    }
}

impl CardedNode for CcusagePeriodsRow {
    fn name(&self) -> NodeName {
        NodeName::fixed(ClaudeCcusagePeriodsSource::NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let sections = { spend_sections(&self.periods, clock) };
        self.gestures(config, from_parent).hover_card(sections)
    }
}
