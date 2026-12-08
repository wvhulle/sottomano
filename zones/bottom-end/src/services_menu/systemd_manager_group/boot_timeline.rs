use std::{iter::once, time::Duration};

use iced::alignment::Horizontal;
use sottomano_surfaces::{
    hover_cards::{
        hover_card_body::{Caption, SectionBody, SectionContent, dictionary_table, headed_table},
        keyed_record_table::{ColumnHeading, RecordCells, TableRecord},
        value_cells::{LabeledValue, ValueCell},
    },
    localized_text::localized_quantities::Quantity,
    shell_theme::status_look::StatusLook,
};
use sottomano_system_readings::systemd_units_journal::boot_timeline::{
    BootTimeline, DurationComparison, LoginStartup, PreviousBootComparison, RankedActivations,
    SlowSystemUnits, SlowUserUnits, UserStartupProgress,
};
use sottomano_toml_config::severity::Severity;

fn timeline_record(
    stage: &str,
    took: Duration,
    comparison: Option<&DurationComparison>,
    meaning: &str,
) -> TableRecord<4> {
    TableRecord::with_cells(
        stage.to_owned(),
        [
            ValueCell::duration(took),
            comparison.map_or(ValueCell::Blank, |comparison| {
                ValueCell::duration(comparison.previous)
            }),
            comparison.map_or(ValueCell::Blank, |comparison| {
                Quantity::signed_share(comparison.change).into()
            }),
            ValueCell::Hint(meaning.to_owned()),
        ],
    )
    .level(comparison.map_or(Severity::Normal, |comparison| comparison.severity))
}

fn login_record(stage: &str, took: Duration, meaning: &str) -> TableRecord<2> {
    TableRecord::with_cells(
        stage.to_owned(),
        [
            ValueCell::duration(took),
            ValueCell::Hint(meaning.to_owned()),
        ],
    )
}

pub(super) fn boot_timeline_section(timeline: &BootTimeline) -> SectionBody {
    let comparison = match &timeline.startup_comparison {
        PreviousBootComparison::Compared(comparison) => Some(comparison),
        PreviousBootComparison::NoPreviousBoot => None,
    };
    let stage_records = timeline.phases.present().into_iter().map(|phase| {
        timeline_record(
            phase.stage.name(),
            phase.duration,
            comparison.and_then(|comparison| comparison.stage(phase.stage)),
            phase.stage.meaning(),
        )
    });
    let os_startup_total = timeline_record(
        "OS startup",
        timeline.phases.os_startup.total(),
        comparison.map(|comparison| &comparison.os_startup),
        "kernel, initrd and userspace together, shown on the bar",
    );
    let caption = match comparison {
        Some(_) => {
            "Difference is this boot against the previous one in the journal. Firmware and loader \
             are not recorded per boot. Amber and red crossed slower_boot_warning_percent and \
             slower_boot_critical_percent and took at least a second longer."
        }
        None => "No previous boot in the journal to compare with.",
    };
    SectionBody {
        caption: Caption::Captioned(caption.into()),
        content: SectionContent::Table(
            headed_table(
                [
                    ColumnHeading::titled("Took"),
                    ColumnHeading::titled("Previous"),
                    ColumnHeading::titled("Difference"),
                    ColumnHeading::titled("Meaning").align_x(Horizontal::Left),
                ],
                stage_records,
            )
            .with_total_record(RecordCells::from(os_startup_total)),
        ),
    }
}

pub(super) fn login_startup_section(login_startup: &LoginStartup) -> SectionBody {
    let UserStartupProgress::Finished(user) = &login_startup.user_startup else {
        return SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Paragraph("no user session has started yet".into()),
        };
    };
    let login_wait = user
        .started_at
        .checked_sub(login_startup.system_finish)
        .map(|gap| login_record("login", gap, "waiting for the first user session manager"));
    SectionBody::from(headed_table(
        [
            ColumnHeading::titled("Took"),
            ColumnHeading::titled("Meaning").align_x(Horizontal::Left),
        ],
        login_wait.into_iter().chain(once(login_record(
            "user session",
            user.duration,
            "user systemd starting units until the default target",
        ))),
    ))
}

fn slow_units_section(ranked: &RankedActivations) -> SectionBody {
    if ranked.slowest_first.is_empty() {
        return SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Paragraph("no units took 0.1 s or longer".into()),
        };
    }
    SectionBody {
        caption: Caption::Captioned(
            "Time from starting to active, for units up before startup finished. Devices and \
             units under 0.1 s are left out; amber ones crossed slow_boot_unit_secs."
                .into(),
        ),
        content: SectionContent::Table(dictionary_table(ranked.slowest_first.iter().map(
            |activation| {
                LabeledValue::new(
                    activation.name.clone(),
                    ValueCell::duration(activation.duration),
                )
                .level(activation.severity)
            },
        ))),
    }
}

pub(super) fn slow_system_units_section(slow_system_units: &SlowSystemUnits) -> SectionBody {
    slow_units_section(&slow_system_units.slowest_units)
}

pub(super) fn slow_user_units_section(slow_user_units: &SlowUserUnits) -> SectionBody {
    match &slow_user_units.user_startup {
        UserStartupProgress::Finished(user) => slow_units_section(&user.slowest_units),
        UserStartupProgress::AwaitingLogin => SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Paragraph("no user session has started yet".into()),
        },
    }
}

pub struct StartupUnitsTimeline<'view> {
    pub timeline: &'view BootTimeline,
}

impl StartupUnitsTimeline<'_> {
    pub fn slow_unit_count(&self) -> usize {
        self.timeline
            .system_startup
            .slowest_units
            .slow_count()
            .checked_add(match &self.timeline.user_startup {
                UserStartupProgress::Finished(user) => user.slowest_units.slow_count(),
                UserStartupProgress::AwaitingLogin => 0,
            })
            .expect("fewer than usize::MAX units are slow to start")
    }

    pub fn state(&self) -> StatusLook {
        let slowest_severity = |ranked: &RankedActivations| -> Severity {
            ranked
                .slowest_first
                .iter()
                .map(|activation| activation.severity)
                .max()
                .unwrap_or_default()
        };
        let system_severity = slowest_severity(&self.timeline.system_startup.slowest_units);
        StatusLook {
            severity: match &self.timeline.user_startup {
                UserStartupProgress::Finished(user) => {
                    system_severity.max(slowest_severity(&user.slowest_units))
                }
                UserStartupProgress::AwaitingLogin => system_severity,
            },
            ..StatusLook::default()
        }
    }
}
