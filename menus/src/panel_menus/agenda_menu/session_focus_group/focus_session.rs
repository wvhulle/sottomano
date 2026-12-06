use chrono::{DateTime, Locale, TimeDelta, Utc};
use maud::Markup;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, SectionTitle, dictionary_table},
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::NodeName,
    localized_text::{localized_durations::duration_text, localized_time::LocalizedTimeFormat},
    notification_toasts::{
        ongoing_toast::{ToastBody, moment_text},
        state_toast::{SeverityToast, StateToast},
        toast_body::definition_list,
    },
};
use sottomano_system_readings::login_session_presence::focus_time_ledger::{
    Accounting, FocusUnit, Interval, ScreenRun, UnitTotal,
};
use sottomano_toml_config::{
    Config,
    severity::{Crossing, Severity, SeverityLimits},
};

use super::{SessionFocusGroup, SessionFocusMessage};
use crate::{
    group_indicators::{
        indicator_alert::IndicatorAlert,
        indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutLabel},
        panel_node::{Held, Indicator, PanelNode},
    },
    panel_menus::agenda_menu::session_focus_group::{WarningSnooze, break_action_buttons},
};

const FOCUS_SESSION_NAME: &str = "Current focus";

pub struct FocusSession<'view> {
    pub accounting: Accounting<'view>,
    pub snooze: WarningSnooze,
}

impl FocusSession<'_> {
    pub(super) fn snoozed_until(&self, now: DateTime<Utc>) -> Option<DateTime<Utc>> {
        match self.snooze {
            WarningSnooze::SnoozedUntil(until) if now < until => Some(until),
            WarningSnooze::SnoozedUntil(_) | WarningSnooze::NotSnoozed => None,
        }
    }

    fn run_length(&self, now: DateTime<Utc>) -> Option<TimeDelta> {
        self.accounting
            .screen_run(now)
            .map(|ScreenRun { since }| now - since)
    }

    fn session_limits(&self) -> SeverityLimits<TimeDelta> {
        SeverityLimits {
            warning: self.accounting.config.session_warning,
            critical: self.accounting.config.session_critical,
        }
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
            FocusUnit::Project(_) => true,
            FocusUnit::App(_) => false,
        });
        let most_used_app = totals.iter().find(|total| match total.unit {
            FocusUnit::App(_) => true,
            FocusUnit::Project(_) => false,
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

    fn session_alerts(&self) -> Section {
        let config = self.accounting.config;
        Section::new(
            SectionTitle::captioned(
                "Session alerts".to_owned(),
                "Alerts follow 'Active since last break'. From the alert, 'Screen off' starts a \
                 break at once, 'Lock screen' starts one once input stays idle, and 'Snooze' \
                 silences the alert for the time shown."
                    .to_owned(),
            ),
            dictionary_table([LabeledValue::new(
                "Snooze lasts",
                ValueCell::duration(config.warning_snooze),
            )]),
        )
    }

    pub fn sections(&self, now: DateTime<Utc>) -> [Section; 2] {
        [self.current_session(now), self.session_alerts()]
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

    fn current_session(&self, now: DateTime<Utc>) -> Section {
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
        Section::new(
            SectionTitle::captioned(
                "Current session".to_owned(),
                "Active means recent keyboard or pointer input. The count starts when the last \
                 break ended; the break rows show what counts as one."
                    .to_owned(),
            ),
            dictionary_table(entries.into_iter().flatten()),
        )
    }
}

impl FocusSession<'_> {
    #[must_use]
    pub fn alert(&self, clock: Clock, locale: Locale) -> IndicatorAlert {
        let severity = self.severity(clock.utc());
        IndicatorAlert::of_severity(FOCUS_SESSION_NAME, severity)
            .limited_by(Crossing::AtOrAbove, &self.session_limits(), |run| {
                format!("active for {}", duration_text(*run, locale))
            })
            .with_state_toast(self.long_session_toast(severity, clock.utc(), locale))
            .with_action_buttons(break_action_buttons())
    }

    pub fn hover_card(&self, clock: Clock) -> Vec<Section> {
        self.sections(clock.utc()).into_iter().collect::<Vec<_>>()
    }
}

impl SessionFocusGroup {
    pub(super) fn focus_session<'view>(&'view self, config: &'view Config) -> FocusSession<'view> {
        FocusSession {
            accounting: self
                .tracker
                .ledger
                .accounted(&config.panel_menus.agenda.session_focus),
            snooze: self.snooze,
        }
    }
}

pub struct FocusSessionRun<'model> {
    pub session_focus: &'model SessionFocusGroup,
}

impl<'model> PanelNode<'model> for FocusSessionRun<'model> {
    type Message = SessionFocusMessage;
    type Interaction = SessionFocusMessage;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed(FOCUS_SESSION_NAME)
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::UserFocus(Weight::Regular).into())
    }

    fn children(&self, config: &'model Config, clock: Clock) -> Vec<Section> {
        self.session_focus.focus_session(config).hover_card(clock)
    }
}

impl<'model> Indicator<'model> for FocusSessionRun<'model> {
    type Reading = ();

    fn reading(&self) -> Held<'model, ()> {
        Held::Current(&())
    }

    fn readout(
        &self,
        _reading: &'model (),
        config: &'model Config,
        clock: Clock,
    ) -> IndicatorReadout {
        let locale = config.calendar.locale;
        let label = self
            .session_focus
            .focus_session(config)
            .run_length(clock.utc())
            .map(|run_length| TimeDelta::minutes(run_length.num_minutes()))
            .filter(|whole_minutes| !whole_minutes.is_zero())
            .map(|whole_minutes| duration_text(whole_minutes, locale));
        IndicatorReadout {
            label: match label {
                Some(text) if !text.is_empty() => ReadoutLabel::Labeled(text),
                Some(_) | None => ReadoutLabel::Unlabeled,
            },
            ..IndicatorReadout::default()
        }
    }

    fn alert(&self, _reading: &'model (), config: &'model Config, clock: Clock) -> IndicatorAlert {
        self.session_focus
            .focus_session(config)
            .alert(clock, config.calendar.locale)
    }
}
