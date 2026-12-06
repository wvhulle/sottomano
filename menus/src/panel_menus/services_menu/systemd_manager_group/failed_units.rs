use std::{borrow::Cow, cmp::Reverse};

use chrono::{DateTime, Locale, Utc};
use iced::alignment::Horizontal;
use maud::{Markup, html};
use sottomano_surfaces::{
    background_runtime::{clock::Clock, terminal_command::TerminalCommand},
    glyph_icons::phosphor::Weight,
    hover_cards::{
        MouseGesture,
        hover_card_body::{
            Section, SectionTable, SectionTitle, headed_table,
            hover_card_source_delivery::AlertWatch,
        },
        keyed_record_table::{ColumnHeading, TableRecord},
        value_cells::ValueCell,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_time::LocalizedTimeFormat,
    notification_toasts::{
        ongoing_toast::{OngoingToast, OngoingToastActionButton, ToastBody, moment_text},
        toast_body::definition_list,
    },
    shell_theme::status_look::StatusLook,
};
use sottomano_system_readings::systemd_units_journal::{
    SystemdUnitScope, UnitStateChange,
    failed_units::{
        FailedUnitInfo, FailedUnitRestart, FailedUnits, ServiceEnding, ServiceOutcome,
        UNIT_FAILURE_PRIORITY,
    },
    journal_coredumps::{CoreFileStorage, CoredumpEntry, CoredumpInspection},
};
use sottomano_toml_config::{
    Config,
    severity::{Crossing, Severity},
};

use crate::{
    group_indicators::{
        indicator_alert::IndicatorAlert,
        indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutBadge},
        panel_node::{Held, Indicator, PanelNode, Presence, Press},
        subscribed_snapshot::SubscribedSnapshot,
    },
    panel_menus::services_menu::systemd_manager_group::{
        SystemdManagerInteraction, SystemdManagerMessage, unit_scope_icon, unit_toast_key,
    },
};

pub(super) fn failed_units_alert(
    failed: &FailedUnits,
    config: &Config,
    clock: Clock,
) -> IndicatorAlert {
    let failed_unit_toasts = failed.units.iter().map(|unit| {
        let open_unit_log = SystemdManagerInteraction::OpenLog(TerminalCommand::journal(
            config,
            failed.scope.follow_units_log_args([unit.name.as_str()]),
        ));
        let inspect_coredump = |crash: &CoredumpEntry, inspection| {
            SystemdManagerInteraction::InspectCoredump(TerminalCommand::running(
                config,
                crash.coredumpctl_args(inspection),
            ))
        };
        let crash = match &unit.ending {
            ServiceEnding::CoreDumped { coredump, .. } => Some(coredump),
            ServiceEnding::Unreported | ServiceEnding::Ended(_) => None,
        };
        let coredump_buttons = crash.into_iter().flat_map(|crash| {
            [
                OngoingToastActionButton {
                    button_label: "Info".to_owned(),
                    severity: Severity::Normal,
                    on_button_pressed: inspect_coredump(crash, CoredumpInspection::Info),
                },
                OngoingToastActionButton {
                    button_label: "Debug".to_owned(),
                    severity: Severity::Normal,
                    on_button_pressed: inspect_coredump(crash, CoredumpInspection::Debug),
                },
            ]
            .into_iter()
            .chain(match &crash.core_file {
                CoreFileStorage::OnDisk(file) => Some(OngoingToastActionButton {
                    button_label: "Copy path".to_owned(),
                    severity: Severity::Normal,
                    on_button_pressed: SystemdManagerInteraction::CopyToClipboard(
                        file.display().to_string(),
                    ),
                }),
                CoreFileStorage::NotOnDisk => None,
            })
        });
        let failure_toast = OngoingToast::new(
            failed_units_name(failed),
            unit_toast_key(failed_units_name(failed), unit.name.clone()),
            UNIT_FAILURE_PRIORITY.severity(),
            Cow::Owned(format!("{} failed", unit.name)),
            match unit.at {
                UnitStateChange::At(at) => at,
                UnitStateChange::Unrecorded => clock.wall,
            },
            open_unit_log.clone(),
        )
        .with_body(failure_summary(unit, clock.utc(), config.calendar.locale));
        [
            OngoingToastActionButton {
                button_label: "Restart".to_owned(),
                severity: Severity::Good,
                on_button_pressed: SystemdManagerInteraction::RestartFailedUnit(
                    FailedUnitRestart {
                        unit_scope: failed.scope,
                        unit: unit.name.clone(),
                    },
                ),
            },
            OngoingToastActionButton {
                button_label: "Journal".to_owned(),
                severity: Severity::Normal,
                on_button_pressed: open_unit_log,
            },
            OngoingToastActionButton {
                button_label: "Copy name".to_owned(),
                severity: Severity::Normal,
                on_button_pressed: SystemdManagerInteraction::CopyToClipboard(unit.name.clone()),
            },
        ]
        .into_iter()
        .chain(coredump_buttons)
        .fold(failure_toast, OngoingToast::with_action_button)
    });
    IndicatorAlert::new(failed_units_name(failed), failed_units_state())
        .critical_past(Crossing::Above, &TOLERATED_FAILED_UNITS, |count| {
            format!("{count} failed units")
        })
        .with_ongoing_toasts(failed_unit_toasts)
}

fn service_outcome_reason(outcome: &ServiceOutcome) -> String {
    let status = outcome.exit_status;
    match outcome.result.as_str() {
        "exit-code" => format!("exited with code {status}"),
        "signal" => format!("killed by signal {status}"),
        "core-dump" => "crashed (core dumped)".to_owned(),
        "timeout" => "timed out".to_owned(),
        "watchdog" => "watchdog timeout".to_owned(),
        "oom-kill" => "killed (out of memory)".to_owned(),
        "start-limit-hit" => "too many restarts".to_owned(),
        "resources" => "could not start (resources)".to_owned(),
        other => other.to_owned(),
    }
}

fn failure_summary(unit: &FailedUnitInfo, now: DateTime<Utc>, locale: Locale) -> ToastBody {
    let mut rows: Vec<(&str, Markup)> = Vec::new();
    if let ServiceEnding::Ended(outcome) | ServiceEnding::CoreDumped { outcome, .. } = &unit.ending
    {
        rows.push(("Reason", html! { (service_outcome_reason(outcome)) }));
    }
    if let UnitStateChange::At(at) = unit.at {
        rows.push((
            "Failed at",
            html! { (moment_text(DateTime::<Utc>::from(at), now, locale)) },
        ));
    }
    if let ServiceEnding::CoreDumped { coredump, .. } = &unit.ending {
        rows.extend([
            ("Signal", html! { (coredump.signal.to_string()) }),
            (
                "Process",
                html! { (coredump.executable.display().to_string()) },
            ),
            ("PID", html! { (coredump.pid) }),
        ]);
        if let CoreFileStorage::OnDisk(file) = &coredump.core_file {
            rows.push(("Core", html! { tt { (file.display().to_string()) } }));
        }
    }
    if rows.is_empty() {
        ToastBody::Bodiless
    } else {
        ToastBody::from(definition_list(rows))
    }
}

const TOLERATED_FAILED_UNITS: usize = 0;

pub(super) fn failed_units_name(failed: &FailedUnits) -> Cow<'static, str> {
    Cow::Borrowed(match failed.scope {
        SystemdUnitScope::UserSession => "Failed user units",
        SystemdUnitScope::SystemWide => "Failed system units",
    })
}

pub(super) fn failed_units_state() -> StatusLook {
    StatusLook {
        severity: UNIT_FAILURE_PRIORITY.severity(),
        ..StatusLook::default()
    }
}

pub(super) fn failed_units_hover_card(failed: &FailedUnits) -> Vec<Section> {
    vec![Section::new(
        SectionTitle::captioned(
            "Units",
            "Units in the failed state now; each toasts until it recovers.",
        ),
        failed_unit_table(&failed.units),
    )]
}

fn failed_unit_table(units: &[FailedUnitInfo]) -> SectionTable {
    let mut newest_first = units.to_vec();
    newest_first.sort_by_key(|unit| Reverse(unit.at));
    headed_table(
        [
            ColumnHeading::titled("Reason").align_x(Horizontal::Left),
            ColumnHeading::titled("Failed"),
        ],
        newest_first.iter().map(failed_unit_info_table_row),
    )
}

fn failed_unit_info_table_row(failed_unit_info: &FailedUnitInfo) -> TableRecord<2> {
    let reason = match &failed_unit_info.ending {
        ServiceEnding::Unreported => ValueCell::Blank,
        ServiceEnding::Ended(outcome) | ServiceEnding::CoreDumped { outcome, .. } => {
            service_outcome_reason(outcome).into()
        }
    };
    let failed = match failed_unit_info.at {
        UnitStateChange::At(at) => ValueCell::Time {
            at: at.into(),
            format: LocalizedTimeFormat::DateAndTime,
        },
        UnitStateChange::Unrecorded => ValueCell::Blank,
    };
    TableRecord::with_cells(failed_unit_info.name.clone(), [reason, failed])
        .level(UNIT_FAILURE_PRIORITY.severity())
}

pub struct FailedUnitsNode<'model> {
    pub snapshot: &'model SubscribedSnapshot<FailedUnits>,
    pub scope: SystemdUnitScope,
}

impl<'model> PanelNode<'model> for FailedUnitsNode<'model> {
    type Message = SystemdManagerMessage;
    type Interaction = SystemdManagerInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed(match self.scope {
            SystemdUnitScope::UserSession => "Failed user units",
            SystemdUnitScope::SystemWide => "Failed system units",
        })
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(
            unit_scope_icon(self.scope)
                .with_weight(Weight::Regular)
                .into(),
        )
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        self.snapshot.sections_described_by(failed_units_hover_card)
    }
}

impl<'model> Indicator<'model> for FailedUnitsNode<'model> {
    type Reading = FailedUnits;

    fn default_watch(&self) -> AlertWatch {
        AlertWatch::Watched
    }

    fn reading(&self) -> Held<'model, FailedUnits> {
        Held::from(self.snapshot)
    }

    fn listed(&self, failed: &'model FailedUnits) -> Presence {
        if Crossing::Above.past(&failed.units.len(), &TOLERATED_FAILED_UNITS) {
            Presence::Listed
        } else {
            Presence::Unlisted
        }
    }

    fn readout(
        &self,
        failed: &'model FailedUnits,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        IndicatorReadout {
            badge: match failed.units.len() {
                0 => ReadoutBadge::Unbadged,
                count => ReadoutBadge::Counted(count),
            },
            ..IndicatorReadout::default()
        }
    }

    fn alert(
        &self,
        failed: &'model FailedUnits,
        config: &'model Config,
        clock: Clock,
    ) -> IndicatorAlert {
        failed_units_alert(failed, config, clock)
    }

    fn pressed(
        &self,
        failed: &'model FailedUnits,
        config: &'model Config,
        gesture: MouseGesture,
    ) -> Press<'model, SystemdManagerInteraction> {
        match gesture {
            MouseGesture::LeftClick => Press::Does {
                does: TerminalCommand::JOURNAL_PRESS_HINT,
                interaction: SystemdManagerInteraction::OpenLog(TerminalCommand::journal(
                    config,
                    failed.follow_log_args(),
                )),
            },
            MouseGesture::MiddleClick | MouseGesture::RightClick | MouseGesture::Scroll => {
                Press::Inert
            }
        }
    }
}
