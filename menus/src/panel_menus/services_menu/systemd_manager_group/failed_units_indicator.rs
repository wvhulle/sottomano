use std::{borrow::Cow, cmp::Reverse};

use chrono::{DateTime, Locale, Utc};
use iced::alignment::Horizontal;
use maud::{Markup, html};
use sottomano_surfaces::{
    background_runtime::{clock::Clock, terminal_command::TerminalCommand},
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, SectionTable, SectionTitle, headed_table},
        keyed_record_table::{ColumnHeading, TableRecord},
        value_cells::ValueCell,
    },
    localized_text::localized_time::LocalizedTimeFormat,
    notification_toasts::{
        ongoing_toast::{OngoingToast, OngoingToastActionButton, ToastBody, moment_text},
        toast_body::definition_list,
    },
    shell_theme::indicator_state::{Activity, IndicatorState},
};
use sottomano_system_readings::{
    desktop_notifications::notification_data::ActionTint,
    systemd_units_journal::{
        SystemdUnitScope, UnitStateChange,
        failed_units::{
            FailedUnitInfo, FailedUnitRestart, FailedUnits, ServiceEnding, ServiceOutcome,
            UNIT_FAILURE_PRIORITY,
        },
        journal_coredumps::{CoreFileStorage, CoredumpEntry, CoredumpInspection},
    },
};
use sottomano_toml_config::Config;

use crate::{
    group_indicators::{
        group_indicator::{GroupIndicator, PanelVisibility},
        indicator_drawing::ReadoutBadge,
        indicator_group_content::IndicatorListing,
        subscribed_snapshot::SubscribedSnapshot,
    },
    panel_menus::services_menu::systemd_manager_group::{
        SystemdManagerInteraction, unit_scope_icon, unit_toast_key,
    },
};

pub(super) fn wired_failed_units_indicator<'view>(
    failed: &'view FailedUnits,
    config: &'view Config,
    clock: Clock,
) -> GroupIndicator<'view> {
    let open_log =
        |args| SystemdManagerInteraction::OpenLog(TerminalCommand::journal(config, args));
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
                    tint: ActionTint::Inspect,
                    on_button_pressed: inspect_coredump(crash, CoredumpInspection::Info),
                },
                OngoingToastActionButton {
                    button_label: "Debug".to_owned(),
                    tint: ActionTint::Inspect,
                    on_button_pressed: inspect_coredump(crash, CoredumpInspection::Debug),
                },
            ]
            .into_iter()
            .chain(match &crash.core_file {
                CoreFileStorage::OnDisk(file) => Some(OngoingToastActionButton {
                    button_label: "Copy path".to_owned(),
                    tint: ActionTint::Inspect,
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
                tint: ActionTint::Proceed,
                on_button_pressed: SystemdManagerInteraction::RestartFailedUnit(
                    FailedUnitRestart {
                        unit_scope: failed.scope,
                        unit: unit.name.clone(),
                    },
                ),
            },
            OngoingToastActionButton {
                button_label: "Journal".to_owned(),
                tint: ActionTint::Inspect,
                on_button_pressed: open_unit_log,
            },
            OngoingToastActionButton {
                button_label: "Copy name".to_owned(),
                tint: ActionTint::Inspect,
                on_button_pressed: SystemdManagerInteraction::CopyToClipboard(unit.name.clone()),
            },
        ]
        .into_iter()
        .chain(coredump_buttons)
        .fold(failure_toast, OngoingToast::with_action_button)
    });
    failed_units_indicator(failed)
        .on_press(
            TerminalCommand::JOURNAL_PRESS_HINT,
            open_log(failed.follow_log_args()),
        )
        .ongoing_toasts(failed_unit_toasts)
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

pub(super) fn failed_units_panel_visibility(failed: &FailedUnits) -> PanelVisibility {
    if failed.units.is_empty() {
        PanelVisibility::Hidden
    } else {
        PanelVisibility::Shown
    }
}

pub(super) fn failed_units_name(failed: &FailedUnits) -> Cow<'static, str> {
    Cow::Borrowed(match failed.scope {
        SystemdUnitScope::UserSession => "Failed user units",
        SystemdUnitScope::SystemWide => "Failed system units",
    })
}

pub(super) fn failed_units_state() -> IndicatorState {
    IndicatorState {
        activity: Activity::On,
        severity: UNIT_FAILURE_PRIORITY.severity(),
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

pub(super) fn failed_units_indicator(failed: &FailedUnits) -> GroupIndicator<'_> {
    let base = GroupIndicator::glyph_only(
        failed_units_name(failed),
        unit_scope_icon(failed.scope)
            .with_weight(Weight::Regular)
            .into(),
        failed_units_state(),
    )
    .with_hover_card(Box::new(move |_| failed_units_hover_card(failed)));
    let badge = match failed.units.len() {
        0 => ReadoutBadge::Unbadged,
        count => ReadoutBadge::Counted(count),
    };
    base.with_badge(badge)
        .with_panel_visibility(failed_units_panel_visibility(failed))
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

fn failed_units_entry<'view>(
    snapshot: &'view SubscribedSnapshot<FailedUnits>,
    failed: &'view FailedUnits,
    config: &'view Config,
    clock: Clock,
) -> GroupIndicator<'view> {
    wired_failed_units_indicator(failed, config, clock).with_hover_card(Box::new(move |_| {
        snapshot.sections_described_by(failed_units_hover_card)
    }))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum FailedUnitsScope {
    System,
    User,
}

pub(super) fn failed_units_listing<'view>(
    failed_units: &'view SubscribedSnapshot<FailedUnits>,
    scope: FailedUnitsScope,
    config: &'view Config,
    clock: Clock,
) -> IndicatorListing<'view> {
    let failed_units_glyph = match scope {
        FailedUnitsScope::System => Phosphor::HardDrives(Weight::Regular),
        FailedUnitsScope::User => Phosphor::User(Weight::Regular),
    };
    failed_units.indicator_listing(
        |held_snapshot| match failed_units_panel_visibility(held_snapshot) {
            PanelVisibility::Shown => {
                vec![failed_units_entry(
                    failed_units,
                    held_snapshot,
                    config,
                    clock,
                )]
            }
            PanelVisibility::Hidden => Vec::new(),
        },
        failed_units_glyph.into(),
    )
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use sottomano_system_readings::systemd_units_journal::SystemdUnitScope;

    use super::*;

    fn failed(name: &str, age: Option<Duration>) -> FailedUnitInfo {
        FailedUnitInfo {
            name: name.to_string(),
            ending: ServiceEnding::Ended(ServiceOutcome {
                result: "exit-code".to_string(),
                exit_status: 1,
            }),
            at: age.map_or(UnitStateChange::Unrecorded, |age| {
                UnitStateChange::At(Clock::real().wall - age)
            }),
        }
    }

    fn table_keys(table: &SectionTable) -> Vec<ValueCell> {
        table.records().map(|record| record.key.clone()).collect()
    }

    #[test]
    fn units_list_newest_first_with_unknown_times_last() {
        let minutes = |count: u64| Some(Duration::from_secs(count * 60));
        let units = FailedUnits {
            units: vec![
                failed("undated.service", None),
                failed("old.service", minutes(180)),
                failed("fresh.service", minutes(1)),
                failed("older.service", minutes(300)),
                failed("recent.service", minutes(20)),
            ],
            scope: SystemdUnitScope::SystemWide,
        };
        assert_eq!(
            table_keys(&failed_unit_table(&units.units)),
            [
                "fresh.service",
                "recent.service",
                "old.service",
                "older.service",
                "undated.service"
            ]
            .map(ValueCell::from)
        );
    }
}
