use std::borrow::Cow;

use chrono::{DateTime, Utc};
use iced::alignment::Horizontal;
use sottomano_surfaces::{
    background_runtime::{clock::Clock, terminal_command::TerminalCommand},
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        MouseGesture,
        hover_card_body::{Section, SectionTitle, headed_table},
        keyed_record_table::{ColumnHeading, TableRecord},
        value_cells::ValueCell,
    },
    indicator_group_identity::NodeName,
    localized_text::{localized_durations::duration_text, localized_time::LocalizedTimeFormat},
    notification_toasts::{
        ongoing_toast::{OngoingToast, moment_text},
        toast_body::definition_list,
    },
};
use sottomano_system_readings::systemd_units_journal::{
    SystemdUnitScope,
    slow_running_jobs::{SlowJob, SlowJobs},
};
use sottomano_toml_config::{
    Config,
    severity::{Crossing, Severity},
};

use super::{SystemdManagerInteraction, SystemdManagerMessage};
use crate::{
    group_indicators::{
        indicator_alert::IndicatorAlert,
        indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutBadge},
        panel_node::{Held, Indicator, PanelNode, Presence, Press},
        subscribed_snapshot::SubscribedSnapshot,
    },
    panel_menus::services_menu::systemd_manager_group::unit_toast_key,
};

const SLOW_JOBS_GLYPH: Phosphor = Phosphor::HourglassMedium(Weight::Regular);

fn slow_job_table_row(slow_job: &SlowJob) -> TableRecord<2> {
    TableRecord::with_cells(
        slow_job.unit.clone(),
        [
            slow_job.job_type.clone().into(),
            ValueCell::Time {
                at: slow_job.started_at.into(),
                format: LocalizedTimeFormat::TimeOfDay,
            },
        ],
    )
    .level(Severity::Warning)
}

pub(super) fn slow_jobs_alert(jobs: &SlowJobs, config: &Config, clock: Clock) -> IndicatorAlert {
    let open_log =
        |args| SystemdManagerInteraction::OpenLog(TerminalCommand::journal(config, args));
    let locale = config.calendar.locale;
    let slow_job_toasts = jobs.jobs.iter().map(|job| {
        let activity = match job.job_type.as_str() {
            "start" => Cow::Borrowed("starting"),
            "stop" => Cow::Borrowed("stopping"),
            "restart" => Cow::Borrowed("restarting"),
            "reload" => Cow::Borrowed("reloading"),
            other => Cow::Owned(format!("running its {other} job")),
        };
        let scope_name = match jobs.scope {
            SystemdUnitScope::UserSession => "user",
            SystemdUnitScope::SystemWide => "system",
        };
        OngoingToast::new(
            slow_jobs_name(jobs),
            unit_toast_key(slow_jobs_name(jobs), job.unit.clone()),
            Severity::Warning,
            Cow::Owned(format!("{} {activity} slowly", job.unit)),
            job.started_at,
            open_log(jobs.scope.follow_units_log_args([job.unit.as_str()])),
        )
        .with_body(definition_list([
            (
                "Since",
                moment_text(DateTime::<Utc>::from(job.started_at), clock.utc(), locale),
            ),
            ("Scope", scope_name.to_owned()),
        ]))
    });
    IndicatorAlert::of_severity(slow_jobs_name(jobs), Severity::Warning)
        .warning_past(
            Crossing::Above,
            &config.panel_menus.services.systemd_manager.slow_job,
            |slow_after| format!("{} of running", duration_text(*slow_after, locale)),
        )
        .with_ongoing_toasts(slow_job_toasts)
}

pub(super) fn slow_jobs_name(jobs: &SlowJobs) -> Cow<'static, str> {
    Cow::Borrowed(match jobs.scope {
        SystemdUnitScope::UserSession => "Slow user jobs",
        SystemdUnitScope::SystemWide => "Slow system jobs",
    })
}

pub(super) fn slow_jobs_hover_card(jobs: &SlowJobs) -> Vec<Section> {
    vec![Section::new(
        SectionTitle::captioned(
            slow_jobs_name(jobs),
            "Start or stop jobs still running after slow_job_secs; each also raises a toast.",
        ),
        headed_table(
            [
                ColumnHeading::titled("Job").align_x(Horizontal::Left),
                ColumnHeading::titled("Since"),
            ],
            jobs.jobs.iter().map(slow_job_table_row),
        ),
    )]
}

pub struct SlowJobsNode<'model> {
    pub snapshot: &'model SubscribedSnapshot<SlowJobs>,
    pub scope: SystemdUnitScope,
}

impl<'model> PanelNode<'model> for SlowJobsNode<'model> {
    type Message = SystemdManagerMessage;
    type Interaction = SystemdManagerInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed(match self.scope {
            SystemdUnitScope::UserSession => "Slow user jobs",
            SystemdUnitScope::SystemWide => "Slow system jobs",
        })
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(SLOW_JOBS_GLYPH.into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        self.snapshot.sections_described_by(slow_jobs_hover_card)
    }
}

impl<'model> Indicator<'model> for SlowJobsNode<'model> {
    type Reading = SlowJobs;

    fn reading(&self) -> Held<'model, SlowJobs> {
        Held::from(self.snapshot)
    }

    fn listed(&self, jobs: &'model SlowJobs) -> Presence {
        if jobs.jobs.is_empty() {
            Presence::Unlisted
        } else {
            Presence::Listed
        }
    }

    fn readout(
        &self,
        jobs: &'model SlowJobs,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        IndicatorReadout {
            badge: match jobs.jobs.len() {
                0 => ReadoutBadge::Unbadged,
                count => ReadoutBadge::Counted(count),
            },
            ..IndicatorReadout::default()
        }
    }

    fn alert(
        &self,
        jobs: &'model SlowJobs,
        config: &'model Config,
        clock: Clock,
    ) -> IndicatorAlert {
        slow_jobs_alert(jobs, config, clock)
    }

    fn pressed(
        &self,
        jobs: &'model SlowJobs,
        config: &'model Config,
        gesture: MouseGesture,
    ) -> Press<'model, SystemdManagerInteraction> {
        match gesture {
            MouseGesture::LeftClick => Press::Does {
                does: TerminalCommand::JOURNAL_PRESS_HINT,
                interaction: SystemdManagerInteraction::OpenLog(TerminalCommand::journal(
                    config,
                    jobs.follow_log_args(),
                )),
            },
            MouseGesture::MiddleClick | MouseGesture::RightClick | MouseGesture::Scroll => {
                Press::Inert
            }
        }
    }
}
