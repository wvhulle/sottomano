use chrono::{DateTime, Locale, TimeDelta, Utc};
use maud::Markup;
use sottomano_panel_nodes::group_indicators::{
    indicator_alert::{NodeAlert, ToastSource},
    node_tree::ChildEvent,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::{
        hover_card_body::{Caption, SectionBody, SectionContent, dictionary_table},
        value_cells::{LabeledValue, ValueCell},
    },
    localized_text::{localized_durations::duration_text, localized_time::LocalizedTimeFormat},
    notification_toasts::{
        ongoing_toast::{ToastBody, moment_text},
        state_toast::{SeverityToast, StateToast},
        toast_body::definition_list,
    },
};
use sottomano_system_readings::{
    ShellSource,
    login_session_presence::focus_time_ledger::{
        Accounting, FocusUnit, Interval, ScreenRun, UnitTotal,
    },
};
use sottomano_toml_config::{
    Config,
    severity::{Crossing, Severity, SeverityLimits},
};

use super::{SessionFocusState, WarningSnooze, focus_alerts::break_action_buttons};
use crate::agenda_menu::session_focus_group::FocusIndicatorMessage;

#[derive(Clone, Copy)]
pub struct FocusSession<'view> {
    pub accounting: Accounting<'view>,
    pub snooze: WarningSnooze,
}

impl ShellSource for FocusSession<'_> {}

impl FocusSession<'_> {
    pub(super) fn snoozed_until(&self, now: DateTime<Utc>) -> Option<DateTime<Utc>> {
        match self.snooze {
            WarningSnooze::SnoozedUntil(until) if now < until => Some(until),
            WarningSnooze::SnoozedUntil(_) | WarningSnooze::NotSnoozed => None,
        }
    }

    pub(super) fn run_length(&self, now: DateTime<Utc>) -> Option<TimeDelta> {
        self.accounting
            .screen_run(now)
            .map(|ScreenRun { since }| now - since)
    }

    fn session_limits(&self) -> SeverityLimits<TimeDelta> {
        self.accounting.config.session_length.converted()
    }

    pub(super) fn severity(&self, now: DateTime<Utc>) -> Severity {
        match self.run_length(now) {
            _ if self.snoozed_until(now).is_some() => Severity::Normal,
            Some(run) => Crossing::AtOrAbove.severity(&run, &self.session_limits()),
            None => Severity::Normal,
        }
    }

    fn screen_run_summary(&self, now: DateTime<Utc>, locale: Locale) -> Option<Markup> {
        let ScreenRun { since } = self.accounting.screen_run(now)?;
        let totals = self.accounting.unit_totals(
            Interval {
                from: since,
                until: now,
            },
            now,
        );
        let most_used_project = totals.iter().find(|total| match total.unit {
            FocusUnit::Project(_) | FocusUnit::Site(_) => true,
            FocusUnit::App(_) => false,
        });
        let most_used_app = totals.iter().find(|total| match total.unit {
            FocusUnit::App(_) => true,
            FocusUnit::Project(_) | FocusUnit::Site(_) => false,
        });
        let unit_rows = |name_key, spent_key, total: &UnitTotal| {
            [
                (name_key, total.unit.label().into_owned()),
                (spent_key, duration_text(total.spent, locale)),
            ]
        };
        Some(definition_list(
            [
                ("Active since", moment_text(since, now, locale)),
                (
                    "Active since last break",
                    duration_text(now - since, locale),
                ),
            ]
            .into_iter()
            .chain(
                most_used_project
                    .into_iter()
                    .flat_map(|total| unit_rows("Project", "Time on project", total)),
            )
            .chain(
                most_used_app
                    .into_iter()
                    .flat_map(|total| unit_rows("App", "Time in app", total)),
            ),
        ))
    }

    pub(super) fn session_alerts(&self) -> SectionBody {
        let config = self.accounting.config;
        SectionBody {
            caption: Caption::Captioned(
                "Alerts follow 'Active since last break'. From the alert, 'Screen off' starts a \
                 break at once, 'Lock screen' starts one once input stays idle, and 'Snooze' \
                 silences the alert for the time shown."
                    .to_owned(),
            ),
            content: SectionContent::Table(dictionary_table([LabeledValue::new(
                "Snooze lasts",
                ValueCell::duration(config.warning_snooze),
            )])),
        }
    }

    pub(super) fn long_session_toast(
        &self,
        severity: Severity,
        now: DateTime<Utc>,
        locale: Locale,
    ) -> StateToast {
        if severity < Severity::Warning {
            return StateToast::NeverNotify;
        }
        let body = match self.screen_run_summary(now, locale) {
            Some(summary) => ToastBody::from(summary),
            None => ToastBody::Bodiless,
        };
        SeverityToast::new(Severity::Warning, "Long focus session")
            .with_body(body)
            .into()
    }

    pub(super) fn current_session_body(&self, now: DateTime<Utc>) -> Option<SectionBody> {
        let last_break = self.accounting.last_break(now);
        let entries = [
            self.accounting.screen_run(now).map(|ScreenRun { since }| {
                LabeledValue::new("Active since last break", ValueCell::duration(now - since))
                    .level(self.severity(now))
            }),
            self.accounting.ledger.screen_off_since().map(|since| {
                LabeledValue::new(
                    "Screen off since",
                    ValueCell::Time {
                        at: since,
                        format: LocalizedTimeFormat::TimeOfDay,
                    },
                )
            }),
            self.snoozed_until(now).map(|until| {
                LabeledValue::new(
                    "Alert snoozed until",
                    ValueCell::Time {
                        at: until,
                        format: LocalizedTimeFormat::TimeOfDay,
                    },
                )
            }),
            last_break.map(|Interval { until, .. }| {
                LabeledValue::new("Last break ended", ValueCell::RelativeMoment(until))
            }),
            last_break.map(|Interval { from, until }| {
                LabeledValue::new("Last break lasted", ValueCell::duration(until - from))
            }),
        ];
        let session_rows: Vec<LabeledValue> = entries.into_iter().flatten().collect();
        if session_rows.is_empty() {
            return None;
        }
        Some(SectionBody {
            caption: Caption::Captioned(
                "Active means recent keyboard or pointer input. The count starts when the last \
                 break ended; the break rows show what counts as one."
                    .to_owned(),
            ),
            content: SectionContent::Table(dictionary_table(session_rows)),
        })
    }

    #[must_use]
    pub fn alert(
        &self,
        clock: Clock,
        locale: Locale,
    ) -> NodeAlert<ChildEvent<FocusIndicatorMessage>> {
        let severity = self.severity(clock.utc());
        NodeAlert::new(
            severity,
            ToastSource::State {
                toast: self.long_session_toast(severity, clock.utc(), locale),
                action_buttons: break_action_buttons().into(),
            },
        )
        .limited_by(Crossing::AtOrAbove, &self.session_limits(), |run| {
            format!("active for {}", duration_text(*run, locale))
        })
    }
}

impl SessionFocusState {
    pub(super) fn focus_session<'view>(&'view self, config: &'view Config) -> FocusSession<'view> {
        FocusSession {
            accounting: self
                .tracker
                .ledger
                .accounted(&config.panel_menus.agenda.focus_session),
            snooze: self.snooze,
        }
    }
}
