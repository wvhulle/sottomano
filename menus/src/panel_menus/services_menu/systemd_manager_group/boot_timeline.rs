use std::{iter::once, time::Duration};

use iced::alignment::Horizontal;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, SectionTitle, dictionary_table, headed_table},
        keyed_record_table::{ColumnHeading, RecordCells, TableRecord},
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::NodeName,
    localized_text::{localized_durations::duration_text, localized_quantities::Quantity},
    shell_theme::status_look::StatusLook,
};
use sottomano_system_readings::{
    SnapshotSource,
    systemd_units_journal::boot_timeline::{
        BootTimeline, DurationComparison, PreviousBootComparison, RankedActivations,
        UserStartupProgress,
    },
};
use sottomano_toml_config::{Config, severity::Severity};

use super::{SystemdManagerGroup, SystemdManagerInteraction, SystemdManagerMessage};
use crate::group_indicators::{
    indicator_alert::IndicatorAlert,
    indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutBadge, ReadoutLabel},
    panel_node::{Held, Indicator, PanelNode},
};

const BOOT_TIMELINE_GLYPH: Phosphor = Phosphor::RocketLaunch(Weight::Regular);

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

pub(super) fn boot_timeline_hover_card(timeline: &BootTimeline) -> Vec<Section> {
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
    let mut login_records: Vec<TableRecord<2>> = Vec::new();
    if let UserStartupProgress::Finished(user) = &timeline.user_startup {
        if let Some(gap) = user.started_at.checked_sub(timeline.system_startup.finish) {
            login_records.push(login_record(
                "login",
                gap,
                "waiting for the first user session manager",
            ));
        }
        login_records.push(login_record(
            "user session",
            user.duration,
            "user systemd starting units until the default target",
        ));
    }
    let caption = match comparison {
        Some(_) => {
            "Difference is this boot against the previous one in the journal. Firmware and loader \
             are not recorded per boot. Amber and red crossed slower_boot_warning_percent and \
             slower_boot_critical_percent and took at least a second longer."
        }
        None => "No previous boot in the journal to compare with.",
    };
    let stages_section = Section::new(
        SectionTitle::captioned("Boot stages", caption),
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
    );
    let login_section = (!login_records.is_empty()).then(|| {
        Section::new(
            "After boot",
            headed_table(
                [
                    ColumnHeading::titled("Took"),
                    ColumnHeading::titled("Meaning").align_x(Horizontal::Left),
                ],
                login_records,
            ),
        )
    });
    once(stages_section)
        .chain(login_section)
        .collect::<Vec<_>>()
}

pub struct StartupUnits<'view> {
    pub timeline: &'view BootTimeline,
}

impl StartupUnits<'_> {
    fn slow_unit_count(&self) -> usize {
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

    fn state(&self) -> StatusLook {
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

    pub fn hover_card(&self) -> Vec<Section> {
        let blame_section = |ranked: &RankedActivations, title: &str| {
            Section::new(
                SectionTitle::captioned(
                    title,
                    "Time from starting to active, for units up before startup finished. Devices \
                     and units under 0.1 s are left out; amber ones crossed slow_boot_unit_secs.",
                ),
                dictionary_table(ranked.slowest_first.iter().map(|activation| {
                    LabeledValue::new(
                        activation.name.clone(),
                        ValueCell::duration(activation.duration),
                    )
                    .level(activation.severity)
                })),
            )
        };
        let mut sections = vec![blame_section(
            &self.timeline.system_startup.slowest_units,
            "Slowest system units at boot",
        )];
        if let UserStartupProgress::Finished(user) = &self.timeline.user_startup {
            sections.push(blame_section(
                &user.slowest_units,
                "Slowest user units at login",
            ));
        }
        sections
    }
}

pub struct BootDuration<'model> {
    pub systemd_manager: &'model SystemdManagerGroup,
}

impl<'model> PanelNode<'model> for BootDuration<'model> {
    type Message = SystemdManagerMessage;
    type Interaction = SystemdManagerInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed(BootTimeline::NAME)
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(BOOT_TIMELINE_GLYPH.into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        self.systemd_manager
            .boot
            .sections_described_by(boot_timeline_hover_card)
    }
}

impl<'model> Indicator<'model> for BootDuration<'model> {
    type Reading = BootTimeline;

    fn reading(&self) -> Held<'model, BootTimeline> {
        Held::from(&self.systemd_manager.boot)
    }

    fn readout(
        &self,
        timeline: &'model BootTimeline,
        config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        let locale = config.calendar.locale;
        IndicatorReadout {
            label: ReadoutLabel::Labeled(match &timeline.startup_comparison {
                PreviousBootComparison::Compared(comparison) => {
                    Quantity::signed_share(comparison.os_startup.change).localized_text(locale)
                }
                PreviousBootComparison::NoPreviousBoot => duration_text(
                    Duration::from_secs(timeline.phases.os_startup.total().as_secs()),
                    locale,
                ),
            }),
            ..IndicatorReadout::default()
        }
    }

    fn alert(
        &self,
        timeline: &'model BootTimeline,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorAlert {
        IndicatorAlert::of_severity(
            BootTimeline::NAME,
            match &timeline.startup_comparison {
                PreviousBootComparison::Compared(comparison) => comparison.os_startup.severity,
                PreviousBootComparison::NoPreviousBoot => Severity::default(),
            },
        )
    }
}

pub struct StartupUnitsNode<'model> {
    pub systemd_manager: &'model SystemdManagerGroup,
}

impl<'model> PanelNode<'model> for StartupUnitsNode<'model> {
    type Message = SystemdManagerMessage;
    type Interaction = SystemdManagerInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed("Startup units")
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::Stack(Weight::Regular).into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        let Some(timeline) = self.systemd_manager.boot.get() else {
            return Vec::new();
        };
        self.systemd_manager
            .boot
            .hover_card_with(StartupUnits { timeline }.hover_card())
    }
}

impl<'model> Indicator<'model> for StartupUnitsNode<'model> {
    type Reading = BootTimeline;

    fn reading(&self) -> Held<'model, BootTimeline> {
        Held::from(&self.systemd_manager.boot).unlisted_while_absent()
    }

    fn readout(
        &self,
        timeline: &'model BootTimeline,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        IndicatorReadout {
            badge: match (StartupUnits { timeline }).slow_unit_count() {
                0 => ReadoutBadge::Unbadged,
                count => ReadoutBadge::Counted(count),
            },
            ..IndicatorReadout::default()
        }
    }

    fn alert(
        &self,
        timeline: &'model BootTimeline,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorAlert {
        IndicatorAlert::new("Startup units", (StartupUnits { timeline }).state())
    }
}
