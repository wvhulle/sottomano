use std::{cmp::Ordering, iter::once};

use chrono::{DateTime, TimeDelta, Utc};
use sottomano_panel_nodes::group_indicators::{
    indicator_alert::NodeAlert,
    node_tree::{ChildEvent, Presence},
};
use sottomano_surfaces::{
    hover_cards::{
        hover_card_body::{Caption, SectionBody, SectionContent, dictionary_table, headed_table},
        keyed_record_table::{ColumnHeading, TableRecord},
        value_cells::{LabeledValue, ValueCell},
    },
    shell_theme::status_look::StatusLook,
};
use sottomano_system_readings::{
    ShellSource,
    ai_usage_spend::usage_quota::Quota,
    login_session_presence::focus_time_ledger::{
        Accounting, BudgetStanding, FocusUnit, LAST_DAY, UnitTotal,
    },
};

use crate::agenda_menu::session_focus_group::FocusIndicatorMessage;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum FocusUnitListing {
    Applications,
    Projects,
}

pub struct DailyTotalsGauge {
    pub computed_at: DateTime<Utc>,
    pub screen_spent: TimeDelta,
    pub screen_budget: BudgetStanding,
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

    pub(super) fn worst(&self) -> Option<Quota> {
        self.quotas().into_iter().max_by(|left_quota, right_quota| {
            left_quota
                .used
                .partial_cmp(&right_quota.used)
                .unwrap_or(Ordering::Equal)
        })
    }

    pub(super) fn listing_presence(&self, listing: FocusUnitListing) -> Presence {
        if self.unit_records(listing).is_empty() {
            Presence::Unlisted
        } else {
            Presence::Listed
        }
    }

    pub(super) fn unit_records(&self, listing: FocusUnitListing) -> Vec<&UnitSpendRecord> {
        self.units
            .iter()
            .filter(|record| {
                listing
                    == match record.total.unit {
                        FocusUnit::App(_) => FocusUnitListing::Applications,
                        FocusUnit::Project(_) | FocusUnit::Site(_) => FocusUnitListing::Projects,
                    }
            })
            .collect()
    }

    pub(super) fn screen(&self) -> SectionBody {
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

pub(super) struct UnitSpendRecord {
    total: UnitTotal,
    budget: BudgetStanding,
}

impl UnitSpendRecord {
    pub(super) fn body(records: &[&Self]) -> SectionBody {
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
    pub fn alert(&self) -> NodeAlert<ChildEvent<FocusIndicatorMessage>> {
        let quotas = self.quotas();
        NodeAlert::quota_pace(Quota::worst_severity(&quotas).unwrap_or_default(), quotas)
    }

    pub(super) fn look(&self) -> StatusLook {
        StatusLook {
            severity: Quota::worst_severity(&self.quotas()).unwrap_or_default(),
            ..StatusLook::default()
        }
    }
}
