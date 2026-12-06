use std::{cmp::Ordering, iter::once};

use chrono::{DateTime, TimeDelta, Utc};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, SectionTitle, dictionary_table, headed_table},
        keyed_record_table::{ColumnHeading, TableRecord},
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::NodeName,
    localized_text::localized_durations::duration_text,
};
use sottomano_system_readings::{
    ai_usage_spend::usage_quota::Quota,
    login_session_presence::focus_time_ledger::{
        Accounting, BudgetStanding, FocusUnit, LAST_DAY, UnitTotal,
    },
};
use sottomano_toml_config::Config;

use super::{SessionFocusGroup, SessionFocusMessage};
use crate::group_indicators::{
    indicator_alert::IndicatorAlert,
    indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutBadge, ReadoutGauge, ReadoutLabel},
    panel_node::{Held, Indicator, PanelNode},
};

const DAILY_BUDGET_NAME: &str = "Daily focus budget";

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
        once(self.screen())
            .chain(UnitSpendRecord::section(&apps, "Applications"))
            .chain(UnitSpendRecord::section(&projects, "Projects"))
            .collect()
    }

    fn screen(&self) -> Section {
        let active = LabeledValue::new("Active (24h)", ValueCell::duration(self.screen_spent))
            .level(self.screen_budget.severity());
        let entries = match &self.screen_budget {
            BudgetStanding::Budgeted(status) => vec![
                active,
                LabeledValue::new("Daily budget", ValueCell::duration(status.budget)),
            ],
            BudgetStanding::Unbudgeted => vec![active],
        };
        Section::new(
            SectionTitle::captioned(
                "Screen".to_owned(),
                "Only active time in the last 24 hours counts, attributed to the focused window's \
                 app and project. A budget turns critical once that time exceeds it."
                    .to_owned(),
            ),
            dictionary_table(entries),
        )
    }
}

struct UnitSpendRecord {
    total: UnitTotal,
    budget: BudgetStanding,
}

impl UnitSpendRecord {
    fn section(records: &[&Self], title: &str) -> Option<Section> {
        if records.is_empty() {
            None
        } else if records
            .iter()
            .any(|record| matches!(record.budget, BudgetStanding::Budgeted(_)))
        {
            Some(Section::new(
                title,
                headed_table(
                    [
                        ColumnHeading::titled("Active (24h)"),
                        ColumnHeading::titled("Daily budget"),
                    ],
                    records.iter().map(|record| record.budgeted_record()),
                ),
            ))
        } else {
            Some(Section::new(
                title,
                headed_table(
                    [ColumnHeading::titled("Active (24h)")],
                    records.iter().map(|record| record.plain_record()),
                ),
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
    pub fn alert(&self) -> IndicatorAlert {
        let quotas = self.quotas();
        IndicatorAlert::of_severity(
            DAILY_BUDGET_NAME,
            Quota::worst_severity(&quotas).unwrap_or_default(),
        )
        .with_quota_windows(quotas)
    }

    pub fn hover_card(&self) -> Vec<Section> {
        self.sections().into_iter().collect::<Vec<_>>()
    }
}

pub struct DailyTotals<'model> {
    pub session_focus: &'model SessionFocusGroup,
}

impl<'model> PanelNode<'model> for DailyTotals<'model> {
    type Message = SessionFocusMessage;
    type Interaction = SessionFocusMessage;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed(DAILY_BUDGET_NAME)
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::HourglassMedium(Weight::Regular).into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        self.session_focus.daily_totals.hover_card()
    }
}

impl<'model> Indicator<'model> for DailyTotals<'model> {
    type Reading = ();

    fn reading(&self) -> Held<'model, ()> {
        Held::Current(&())
    }

    fn readout(
        &self,
        _reading: &'model (),
        config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        let totals = &self.session_focus.daily_totals;
        let coarse = |length| duration_text(length, config.calendar.locale);
        let spent = coarse(totals.screen_spent);
        IndicatorReadout {
            label: ReadoutLabel::Labeled(match &totals.screen_budget {
                BudgetStanding::Budgeted(status) => format!("{spent} / {}", coarse(status.budget)),
                BudgetStanding::Unbudgeted => spent,
            }),
            gauge: match totals.worst() {
                Some(quota) => ReadoutGauge::Gauged {
                    fill: quota.used,
                    live: quota.used,
                },
                None => ReadoutGauge::Ungauged,
            },
            badge: ReadoutBadge::Unbadged,
        }
    }

    fn alert(
        &self,
        _reading: &'model (),
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorAlert {
        self.session_focus.daily_totals.alert()
    }
}
