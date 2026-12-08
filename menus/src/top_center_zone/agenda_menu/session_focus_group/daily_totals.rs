use std::{cmp::Ordering, iter::once};

use chrono::{DateTime, TimeDelta, Utc};
use corredo::popovers::{MenuRow, MenuRowContent};
use iced::Element;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{
            Caption, Section, SectionBadge, SectionBody, SectionContent, dictionary_table,
            headed_table, hover_card_source_delivery::HoverCard,
        },
        keyed_record_table::{ColumnHeading, TableRecord},
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::NodeName,
    localized_text::localized_durations::duration_text,
    shell_theme::{
        engaged_looks::status_glyph, menu_row_metrics::menu_metrics, status_look::StatusLook,
        themed_text::panel_text,
    },
};
use sottomano_system_readings::{
    ai_usage_spend::usage_quota::Quota,
    login_session_presence::focus_time_ledger::{
        Accounting, BudgetStanding, FocusUnit, LAST_DAY, UnitTotal,
    },
};
use sottomano_toml_config::Config;

use crate::{
    group_indicators::{
        gauge::Gauge,
        indicator_alert::NodeAlert,
        node_tree::{
            CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage,
            PanelItem, PanelNode,
        },
    },
    top_center_zone::agenda_menu::session_focus_group::SessionFocusReadings,
};

pub(super) const DAILY_BUDGET_NAME: &str = "Daily focus budget";

pub struct DailyTotalsGauge {
    pub computed_at: DateTime<Utc>,
    screen_spent: TimeDelta,
    screen_budget: BudgetStanding,
    units: Vec<UnitSpendRecord>,
}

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

    pub fn sections(&self) -> Vec<Section> {
        let (apps, projects): (Vec<&UnitSpendRecord>, Vec<&UnitSpendRecord>) = self
            .units
            .iter()
            .partition(|record| matches!(record.total.unit, FocusUnit::App(_)));
        once(Section {
            title: "Screen",
            badge: SectionBadge::ShellBuilt,
            body: self.screen(),
        })
        .chain(UnitSpendRecord::section(&apps, "Applications"))
        .chain(UnitSpendRecord::section(&projects, "Projects"))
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
    fn section(records: &[&Self], title: &'static str) -> Option<Section> {
        if records.is_empty() {
            None
        } else if records
            .iter()
            .any(|record| matches!(record.budget, BudgetStanding::Budgeted(_)))
        {
            Some(Section {
                title,
                badge: SectionBadge::ShellBuilt,
                body: SectionBody::from(headed_table(
                    [
                        ColumnHeading::titled("Active (24h)"),
                        ColumnHeading::titled("Daily budget"),
                    ],
                    records.iter().map(|record| record.budgeted_record()),
                )),
            })
        } else {
            Some(Section {
                title,
                badge: SectionBadge::ShellBuilt,
                body: SectionBody::from(headed_table(
                    [ColumnHeading::titled("Active (24h)")],
                    records.iter().map(|record| record.plain_record()),
                )),
            })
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
        NodeAlert::from(Quota::worst_severity(&quotas).unwrap_or_default())
            .with_quota_windows(quotas)
    }

    fn look(&self) -> StatusLook {
        StatusLook {
            severity: Quota::worst_severity(&self.quotas()).unwrap_or_default(),
            ..StatusLook::default()
        }
    }
}

pub struct DailyTotals {
    pub state: IndicatorState,
}

impl DailyTotals {
    pub fn sections(&self, totals: &DailyTotalsGauge) -> Vec<Section> {
        totals.sections()
    }
}

impl PanelNode for DailyTotals {
    type Message = NodeStateMessage;
    type FromParent<'parent> = &'parent SessionFocusReadings;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, NodeStateMessage> {
        fn value_view<'node>(
            config: &Config,
            totals: &DailyTotalsGauge,
        ) -> Element<'node, NodeStateMessage> {
            if let Some(quota) = totals.worst() {
                Gauge::new(
                    quota.used,
                    totals.look(),
                    config.theme.font.icon_size_px,
                    config.theme.line_widths.fill_gauges,
                )
                .into()
            } else {
                let coarse = |length| duration_text(length, config.calendar.locale);
                let spent = coarse(totals.screen_spent);
                panel_text(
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

        fn icon_view<'node>(
            config: &Config,
            totals: &DailyTotalsGauge,
        ) -> Element<'node, NodeStateMessage> {
            status_glyph(
                Phosphor::HourglassMedium(Weight::Regular).into(),
                totals.look(),
                config.theme.font.icon_size_px,
            )
        }

        let totals = &from_parent.daily_totals;
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config, totals))
                    .value(value_view(config, totals))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(icon_view(config, totals))
                .value(value_view(config, totals))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => value_view(config, totals),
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
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        self.gestures(config, from_parent)
            .hover_card(self.sections(&from_parent.daily_totals))
    }
}
