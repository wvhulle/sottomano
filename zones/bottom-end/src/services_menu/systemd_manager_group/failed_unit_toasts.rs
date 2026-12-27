use std::borrow::Cow;

use chrono::{DateTime, Locale, Utc};
use maud::{Markup, html};
use sottomano_panel_nodes::group_indicators::{
    indicator_alert::{NodeAlert, ToastSource},
    node_tree::ChildEvent,
};
use sottomano_surfaces::{
    background_runtime::{clock::Clock, terminal_command::TerminalCommand},
    glyph_icons::phosphor::{Phosphor, Weight},
    notification_toasts::{
        ongoing_toast::{OngoingToast, ToastActionButton, ToastBody, moment_text},
        toast_body::definition_list,
    },
};
use sottomano_system_readings::{
    desktop_notifications::notification_data::ActionButtonTone,
    systemd_units_journal::{
        UnitStateChange,
        failed_units::{
            FailedUnitInfo, FailedUnitRestart, FailedUnits, ServiceEnding, ServiceOutcome,
            UNIT_FAILURE_PRIORITY,
        },
        journal_coredumps::{CoreFileStorage, CoredumpEntry, CoredumpInspection},
    },
};
use sottomano_toml_config::{
    Config,
    severity::{Crossing, Severity},
};

use super::{
    SystemdIndicatorMessage,
    failed_units::{TOLERATED_FAILED_UNITS, failed_units_key},
    unit_toast_key,
};

pub(super) fn failed_units_alert(
    failed: &FailedUnits,
    config: &Config,
    clock: Clock,
) -> NodeAlert<ChildEvent<SystemdIndicatorMessage>> {
    let failed_unit_toasts = failed.units.iter().map(|unit| {
        let open_unit_log =
            ChildEvent::Node(SystemdIndicatorMessage::OpenLog(TerminalCommand::journal(
                config,
                failed.scope.follow_units_log_args([unit.name.as_str()]),
            )));
        let inspect_coredump = |crash: &CoredumpEntry, inspection| {
            ChildEvent::Node(SystemdIndicatorMessage::InspectCoredump(
                TerminalCommand::running(config, crash.coredumpctl_launch(inspection)),
            ))
        };
        let crash = match &unit.ending {
            ServiceEnding::CoreDumped { coredump, .. } => Some(coredump),
            ServiceEnding::Unreported | ServiceEnding::Ended(_) => None,
        };
        let coredump_buttons = crash.into_iter().flat_map(|crash| {
            [
                ToastActionButton {
                    glyph: Phosphor::Info(Weight::Regular).into(),
                    button_label: "Info".to_owned(),
                    tone: ActionButtonTone::Plain,
                    on_button_pressed: inspect_coredump(crash, CoredumpInspection::Info),
                },
                ToastActionButton {
                    glyph: Phosphor::Bug(Weight::Regular).into(),
                    button_label: "Debug".to_owned(),
                    tone: ActionButtonTone::Plain,
                    on_button_pressed: inspect_coredump(crash, CoredumpInspection::Debug),
                },
            ]
            .into_iter()
            .chain(match &crash.core_file {
                CoreFileStorage::OnDisk(file) => Some(ToastActionButton {
                    glyph: Phosphor::Copy(Weight::Regular).into(),
                    button_label: "Copy path".to_owned(),
                    tone: ActionButtonTone::Plain,
                    on_button_pressed: ChildEvent::Node(SystemdIndicatorMessage::CopyToClipboard(
                        file.display().to_string(),
                    )),
                }),
                CoreFileStorage::NotOnDisk => None,
            })
        });
        let failure_toast = OngoingToast::new(
            Cow::Borrowed(failed_units_key(failed.scope).title()),
            unit_toast_key(failed_units_key(failed.scope), unit.name.clone()),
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
            ToastActionButton {
                glyph: Phosphor::ArrowClockwise(Weight::Regular).into(),
                button_label: "Restart".to_owned(),
                tone: ActionButtonTone::Affirmative,
                on_button_pressed: ChildEvent::Node(SystemdIndicatorMessage::RestartFailedUnit(
                    FailedUnitRestart {
                        unit_scope: failed.scope,
                        unit: unit.name.clone(),
                    },
                )),
            },
            ToastActionButton {
                glyph: Phosphor::Scroll(Weight::Regular).into(),
                button_label: "Journal".to_owned(),
                tone: ActionButtonTone::Plain,
                on_button_pressed: open_unit_log,
            },
            ToastActionButton {
                glyph: Phosphor::Copy(Weight::Regular).into(),
                button_label: "Copy name".to_owned(),
                tone: ActionButtonTone::Plain,
                on_button_pressed: ChildEvent::Node(SystemdIndicatorMessage::CopyToClipboard(
                    unit.name.clone(),
                )),
            },
        ]
        .into_iter()
        .chain(coredump_buttons)
        .fold(failure_toast, OngoingToast::with_action_button)
    });
    NodeAlert::new(
        Severity::Normal,
        ToastSource::Ongoing(failed_unit_toasts.collect()),
    )
    .critical_past(Crossing::Above, &TOLERATED_FAILED_UNITS, |count| {
        format!("{count} failed units")
    })
}

pub(super) fn service_outcome_reason(outcome: &ServiceOutcome) -> String {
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
