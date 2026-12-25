use std::{cmp::Ordering, iter::once};

use chrono::{DateTime, TimeDelta, Utc};
use corredo::popovers::{MenuRow, MenuRowContent};
use iced::Element;
use sottomano_panel_nodes::group_indicators::{
    gauge::Gauge,
    indicator_alert::NodeAlert,
    node_tree::{
        CardedNode, DrawPlacement, GroupState, NodeAction, NodeStateMessage, PanelItem, PanelNode,
        ToastingState,
    },
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{
            Caption, Section, SectionBody, SectionContent, dictionary_table, headed_table,
            shown_hover_card::HoverCard,
        },
        keyed_record_table::{ColumnHeading, TableRecord},
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::NodeName,
    localized_text::localized_durations::duration_text,
    shell_theme::{
        alert_recovery::ShownLook, engaged_looks::status_glyph, menu_row_metrics::menu_metrics,
        status_look::StatusLook, themed_text::panel_figures,
    },
};
use sottomano_system_readings::{
    ShellSource,
    ai_usage_spend::usage_quota::Quota,
    login_session_presence::focus_time_ledger::{
        Accounting, BudgetStanding, FocusUnit, LAST_DAY, UnitTotal,
    },
};
use sottomano_toml_config::Config;

use crate::agenda_menu::session_focus_group::SessionFocusState;

pub(super) const DAILY_BUDGET_NAME: &str = "Daily focus budget";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FocusUnitListing {
    Applications,
    Projects,
}

pub struct DailyTotalsGauge {
    pub computed_at: DateTime<Utc>,
    screen_spent: TimeDelta,
    screen_budget: BudgetStanding,
    units: Vec<UnitSpendRecord>,
}

impl ShellSource for DailyTotalsGauge {}

impl DailyTotalsGauge {
    pub fn new(accounting: &Accounting<'_>, now: DateTime<Utc>) -> Self {
        let last_day = LAST_DAY.ending_at(now);
        Self {
            computed_at: now,
            screen_spent: accounting.screen_spent(last_day, now),
            screen_budget: accounting.screen_budget_standing(now),
            units: accounting
                .unit_totals(last_day, now)
                .into_iter()
                .map(|total| UnitSpendRecord {
                    budget: total.budget_standing(now),
                    total,
                })
                .collect(),
        }
    }

    fn worst(&self) -> Option<Quota> {
        self.quotas().into_iter().max_by(|left_quota, right_quota| {
            left_quota
                .used
                .partial_cmp(&right_quota.used)
                .unwrap_or(Ordering::Equal)
        })
    }

    pub fn sections(&self, config: &Config, clock: Clock) -> Vec<Section> {
        let applications = if self.unit_records(FocusUnitListing::Applications).is_empty() {
            Vec::new()
        } else {
            vec![Section::shell(
                "Applications",
                self,
                config,
                clock,
                |gauge, _config, _clock| {
                    UnitSpendRecord::body(&gauge.unit_records(FocusUnitListing::Applications))
                },
            )]
        };
        let projects = if self.unit_records(FocusUnitListing::Projects).is_empty() {
            Vec::new()
        } else {
            vec![Section::shell(
                "Projects",
                self,
                config,
                clock,
                |gauge, _config, _clock| {
                    UnitSpendRecord::body(&gauge.unit_records(FocusUnitListing::Projects))
                },
            )]
        };
        once(Section::shell(
            "Screen",
            self,
            config,
            clock,
            |gauge, _config, _clock| gauge.screen(),
        ))
        .chain(applications)
        .chain(projects)
        .collect()
    }

    fn unit_records(&self, listing: FocusUnitListing) -> Vec<&UnitSpendRecord> {
        self.units
            .iter()
            .filter(|record| {
                matches!(
                    (listing, &record.total.unit),
                    (FocusUnitListing::Applications, FocusUnit::App(_))
                        | (FocusUnitListing::Projects, FocusUnit::Project(_))
                )
            })
            .collect()
    }

    fn screen(&self) -> SectionBody {
        let active = LabeledValue::new("Active (24h)", ValueCell::duration(self.screen_spent))
            .level(self.screen_budget.severity());
        let entries = match &self.screen_budget {
            BudgetStanding::Budgeted(status) => vec![
                active,
                LabeledValue::new("Daily budget", ValueCell::duration(status.budget)),
            ],
            BudgetStanding::Unbudgeted => vec![active],
        };
        SectionBody {
            caption: Caption::Captioned(
                "Only active time in the last 24 hours counts, attributed to the focused window's \
                 app and project. A budget turns critical once that time exceeds it."
                    .to_owned(),
            ),
            content: SectionContent::Table(dictionary_table(entries)),
        }
    }
}

struct UnitSpendRecord {
    total: UnitTotal,
    budget: BudgetStanding,
}

impl UnitSpendRecord {
    fn body(records: &[&Self]) -> SectionBody {
        if records
            .iter()
            .any(|record| matches!(record.budget, BudgetStanding::Budgeted(_)))
        {
            SectionBody::from(headed_table(
                [
                    ColumnHeading::titled("Active (24h)"),
                    ColumnHeading::titled("Daily budget"),
                ],
                records.iter().map(|record| record.budgeted_record()),
            ))
        } else {
            SectionBody::from(headed_table(
                [ColumnHeading::titled("Active (24h)")],
                records.iter().map(|record| record.plain_record()),
            ))
        }
    }

    fn plain_record(&self) -> TableRecord<1> {
        let level = self.budget.severity();
        TableRecord::with_cells(
            self.total.unit.label().into_owned(),
            [ValueCell::duration(self.total.spent)],
        )
        .level(level)
    }

    fn budgeted_record(&self) -> TableRecord<2> {
        let level = self.budget.severity();
        TableRecord::with_cells(
            self.total.unit.label().into_owned(),
            [
                ValueCell::duration(self.total.spent),
                match &self.budget {
                    BudgetStanding::Budgeted(status) => ValueCell::duration(status.budget),
                    BudgetStanding::Unbudgeted => ValueCell::Blank,
                },
            ],
        )
        .level(level)
    }
}

impl DailyTotalsGauge {
    pub fn quotas(&self) -> Vec<Quota> {
        self.units
            .iter()
            .map(|record| &record.budget)
            .chain(once(&self.screen_budget))
            .filter_map(|budget| match budget {
                BudgetStanding::Budgeted(status) => Some(status.quota.clone()),
                BudgetStanding::Unbudgeted => None,
            })
            .collect()
    }
}

impl DailyTotalsGauge {
    #[must_use]
    pub fn alert(&self) -> NodeAlert<NodeStateMessage> {
        let quotas = self.quotas();
        NodeAlert::quota_pace(Quota::worst_severity(&quotas).unwrap_or_default(), quotas)
    }

    fn look(&self) -> StatusLook {
        StatusLook {
            severity: Quota::worst_severity(&self.quotas()).unwrap_or_default(),
            ..StatusLook::default()
        }
    }
}

pub struct DailyTotals {
    pub state: ToastingState,
}

impl DailyTotals {
    pub fn sections(totals: &DailyTotalsGauge, config: &Config, clock: Clock) -> Vec<Section> {
        totals.sections(config, clock)
    }
}

impl PanelNode for DailyTotals {
    type Message = NodeStateMessage;
    type FromParent<'parent> = &'parent SessionFocusState;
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
            config: &Config,
            totals: &DailyTotalsGauge,
            look: ShownLook,
        ) -> Element<'node, NodeStateMessage> {
            if let Some(quota) = totals.worst() {
                Gauge::new(
                    quota.used,
                    look,
                    config.theme.font.icon_size_px,
                    config.theme.line_widths.fill_gauges,
                )
                .into()
            } else {
                let coarse = |length| duration_text(length, config.calendar.locale);
                let spent = coarse(totals.screen_spent);
                panel_figures(
                    &config.theme.font,
                    match &totals.screen_budget {
                        BudgetStanding::Budgeted(status) => {
                            format!("{spent} / {}", coarse(status.budget))
                        }
                        BudgetStanding::Unbudgeted => spent,
                    },
                )
                .into()
            }
        }

        fn icon_view<'node>(config: &Config, look: ShownLook) -> Element<'node, NodeStateMessage> {
            status_glyph(
                Phosphor::HourglassMedium(Weight::Regular).into(),
                look,
                config.theme.font.icon_size_px,
            )
        }

        let totals = &from_parent.daily_totals;
        let look = self
            .state
            .indicator
            .recovery
            .shown_look(totals.look(), clock);
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config, look))
                    .value(value_view(config, totals, look))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(icon_view(config, look))
                .value(value_view(config, totals, look))
                .view(&self.state.indicator, parent_state, config),
            DrawPlacement::Handle(_) => value_view(config, totals, look),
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

impl CardedNode for DailyTotals {
    fn name(&self) -> NodeName {
        NodeName::fixed(DAILY_BUDGET_NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        self.gestures(config, from_parent)
            .hover_card(DailyTotals::sections(
                &from_parent.daily_totals,
                config,
                clock,
            ))
    }
}
