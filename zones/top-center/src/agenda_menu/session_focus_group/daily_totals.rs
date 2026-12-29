use std::{
    cmp::Ordering,
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    iter::once,
    ops::Index,
};

use chrono::{DateTime, TimeDelta, Utc};
use corredo::popovers::ControlledValue;
use iced::Element;
use sottomano_panel_nodes::group_indicators::{
    gauge::Gauge,
    indicator_alert::NodeAlert,
    node_tree::{
        ChildEvent, ChildState, IndicatorNode, NodeAction, Presence, SectionNode,
        panel_node::PanelNode,
    },
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{
            Caption, Section, SectionBody, SectionContent, dictionary_table, headed_table,
        },
        keyed_record_table::{ColumnHeading, TableRecord},
        value_cells::{LabeledValue, ValueCell},
    },
    localized_text::localized_durations::duration_text,
    shell_theme::{
        engaged_looks::status_glyph, status_look::StatusLook, themed_text::panel_figures,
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

use crate::agenda_menu::session_focus_group::{
    FocusIndicatorMessage, SessionFocusGroup, SessionFocusInput,
};

const SCREEN_TITLE: &str = "Screen";
const APPLICATIONS_TITLE: &str = "Applications";
const PROJECTS_TITLE: &str = "Projects";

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

    fn listing_presence(&self, listing: FocusUnitListing) -> Presence {
        if self.unit_records(listing).is_empty() {
            Presence::Unlisted
        } else {
            Presence::Listed
        }
    }

    fn unit_records(&self, listing: FocusUnitListing) -> Vec<&UnitSpendRecord> {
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
    pub fn alert(&self) -> NodeAlert<ChildEvent<FocusIndicatorMessage>> {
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
    pub state: ChildState,
    pub sections: BTreeMap<DailyTotalsSection, SectionNode<DailyTotals>>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DailyTotalsSection {
    Screen,
    Applications,
    Projects,
}

impl Default for DailyTotals {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::from([
                (
                    DailyTotalsSection::Screen,
                    SectionNode::<DailyTotals>::listed(
                        SCREEN_TITLE,
                        |_node, input, config, clock| {
                            Section::shell(
                                SCREEN_TITLE,
                                input.daily_totals,
                                config,
                                clock,
                                |gauge, _config, _clock| gauge.screen(),
                            )
                        },
                    ),
                ),
                (
                    DailyTotalsSection::Applications,
                    SectionNode::<DailyTotals> {
                        title: APPLICATIONS_TITLE,
                        presence: |_node, input| {
                            input
                                .daily_totals
                                .listing_presence(FocusUnitListing::Applications)
                        },
                        draw: |_node, input, config, clock| {
                            Section::shell(
                                APPLICATIONS_TITLE,
                                input.daily_totals,
                                config,
                                clock,
                                |gauge, _config, _clock| {
                                    UnitSpendRecord::body(
                                        &gauge.unit_records(FocusUnitListing::Applications),
                                    )
                                },
                            )
                        },
                    },
                ),
                (
                    DailyTotalsSection::Projects,
                    SectionNode::<DailyTotals> {
                        title: PROJECTS_TITLE,
                        presence: |_node, input| {
                            input
                                .daily_totals
                                .listing_presence(FocusUnitListing::Projects)
                        },
                        draw: |_node, input, config, clock| {
                            Section::shell(
                                PROJECTS_TITLE,
                                input.daily_totals,
                                config,
                                clock,
                                |gauge, _config, _clock| {
                                    UnitSpendRecord::body(
                                        &gauge.unit_records(FocusUnitListing::Projects),
                                    )
                                },
                            )
                        },
                    },
                ),
            ]),
        }
    }
}

impl Display for DailyTotals {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("Daily focus budget")
    }
}

impl Index<DailyTotalsSection> for DailyTotals {
    type Output = SectionNode<DailyTotals>;

    fn index(&self, section: DailyTotalsSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for DailyTotals {
    type ChildKey = DailyTotalsSection;
    type Child = SectionNode<DailyTotals>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = SessionFocusInput<'parent>;
    type Message = FocusIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = DailyTotalsSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<SessionFocusGroup> for DailyTotals {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn icon<'node>(
        &'node self,
        input: SessionFocusInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> Element<'node, FocusIndicatorMessage> {
        let recovery = &self.state.indicator().recovery;
        status_glyph(
            Phosphor::HourglassMedium(Weight::Regular).into(),
            recovery.shown_look(input.daily_totals.look(), clock),
            config.theme.font.icon_size_px,
        )
    }

    fn value<'node>(
        &'node self,
        input: SessionFocusInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> ControlledValue<'node, FocusIndicatorMessage> {
        let totals = input.daily_totals;
        let recovery = &self.state.indicator().recovery;
        let shown_value = if let Some(quota) = totals.worst() {
            Gauge::new(
                quota.used,
                recovery.shown_look(totals.look(), clock),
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
        };
        ControlledValue::Uncontrolled(shown_value)
    }

    fn reading_changed(
        &mut self,
        input: SessionFocusInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ChildEvent<FocusIndicatorMessage>> {
        self.state.raised(
            input.daily_totals.alert(),
            self.to_string(),
            config,
            clock,
            input.group_state,
        )
    }
}
