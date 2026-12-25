use chrono::{DateTime, Locale, TimeDelta, Utc};
use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{Element, widget::Space};
use maud::Markup;
use sottomano_panel_nodes::group_indicators::{
    indicator_alert::{NodeAlert, ToastSource},
    node_tree::{
        CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, PanelItem, PanelNode,
        ToastingState,
    },
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{
            Caption, Section, SectionBody, SectionContent, dictionary_table,
            shown_hover_card::HoverCard,
        },
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::NodeName,
    localized_text::{localized_durations::duration_text, localized_time::LocalizedTimeFormat},
    notification_toasts::{
        ongoing_toast::{ToastBody, moment_text},
        state_toast::{SeverityToast, StateToast},
        toast_body::definition_list,
    },
    shell_theme::{
        engaged_looks::status_glyph, menu_row_metrics::menu_metrics, status_look::StatusLook,
        themed_text::panel_figures,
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

use super::{
    FocusAlertMessage, SessionFocusState, WarningSnooze, focus_alerts::break_action_buttons,
};

pub const FOCUS_SESSION_NAME: &str = "Current focus";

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

    fn run_length(&self, now: DateTime<Utc>) -> Option<TimeDelta> {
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

    fn session_alerts(&self) -> SectionBody {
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

    pub fn sections(&self, config: &Config, clock: Clock) -> Vec<Section> {
        let current_session = match self.current_session_body(clock.utc()) {
            Some(_) => vec![Section::shell(
                "Current session",
                self,
                config,
                clock,
                |session, _config, clock| {
                    session
                        .current_session_body(clock.utc())
                        .expect("the session had rows a moment ago")
                },
            )],
            None => Vec::new(),
        };
        current_session
            .into_iter()
            .chain([Section::shell(
                "Session alerts",
                self,
                config,
                clock,
                |session, _config, _clock| session.session_alerts(),
            )])
            .collect()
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

    fn current_session_body(&self, now: DateTime<Utc>) -> Option<SectionBody> {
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
}

impl FocusSession<'_> {
    #[must_use]
    pub fn alert(&self, clock: Clock, locale: Locale) -> NodeAlert<FocusAlertMessage> {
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

pub struct FocusSessionRun {
    pub state: ToastingState,
}

impl FocusSessionRun {
    pub fn icon_view<'node, Message: 'node>(
        &self,
        config: &Config,
        focus_state: &SessionFocusState,
        clock: Clock,
    ) -> Element<'node, Message> {
        status_glyph(
            Phosphor::UserFocus(Weight::Regular).into(),
            self.state.indicator.recovery.shown_look(
                StatusLook {
                    severity: focus_state.focus_session(config).severity(clock.utc()),
                    ..StatusLook::default()
                },
                clock,
            ),
            config.theme.font.icon_size_px,
        )
    }

    pub fn value_view<'node, Message: 'node>(
        config: &Config,
        focus_state: &SessionFocusState,
        clock: Clock,
    ) -> Element<'node, Message> {
        let whole_minutes = focus_state
            .focus_session(config)
            .run_length(clock.utc())
            .map(|run_length| TimeDelta::minutes(run_length.num_minutes()));
        match whole_minutes {
            Some(whole_minutes) if !whole_minutes.is_zero() => panel_figures(
                &config.theme.font,
                duration_text(whole_minutes, config.calendar.locale),
            )
            .into(),
            Some(_) | None => Space::new().into(),
        }
    }
}

impl PanelNode for FocusSessionRun {
    type Message = FocusAlertMessage;
    type FromParent<'parent> = &'parent SessionFocusState;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, FocusAlertMessage> {
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| self.icon_view(config, from_parent, clock))
                    .value(Self::value_view(config, from_parent, clock))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(self.icon_view(config, from_parent, clock))
                .value(Self::value_view(config, from_parent, clock))
                .view(&self.state.indicator, parent_state, config),
            DrawPlacement::Handle(_) => Self::value_view(config, from_parent, clock),
        }
    }

    fn update(
        &mut self,
        message: FocusAlertMessage,
        _config: &Config,
        _clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<FocusAlertMessage> {
        match message {
            FocusAlertMessage::State(message) => self.state.update(message, parent_state),
            FocusAlertMessage::BreakStarted(_) | FocusAlertMessage::WarningSnoozed => {
                NodeAction::None
            }
        }
    }
}

impl CardedNode for FocusSessionRun {
    fn name(&self) -> NodeName {
        NodeName::fixed(FOCUS_SESSION_NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let focus_state = from_parent;
        let sections: Vec<Section> = {
            focus_state
                .focus_session(config)
                .sections(config, clock)
                .into_iter()
                .collect()
        };
        self.gestures(config, from_parent).hover_card(sections)
    }
}
