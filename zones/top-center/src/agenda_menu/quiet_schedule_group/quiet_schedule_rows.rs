use chrono::{DateTime, Local, Utc};
use sottomano_panel_nodes::group_indicators::node_tree::Presence;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, SectionBody, dictionary_table},
        value_cells::{LabeledValue, ValueCell},
    },
    localized_text::localized_time::LocalizedTimeFormat,
};
use sottomano_system_readings::ShellSource;
use sottomano_toml_config::Config;

use super::{
    quiet_schedule_control::QuietScheduleControl,
    quiet_window::{QuietPhase, QuietScheduleAdherence},
};

pub const NEXT_CHANGE_TITLE: &str = "Next change";

impl ShellSource for QuietScheduleControl {}

impl QuietScheduleControl {
    #[must_use]
    pub fn next_change_presence(&self, now: DateTime<Local>) -> Presence {
        if next_change_rows(self, now).is_empty() {
            Presence::Unlisted
        } else {
            Presence::Listed
        }
    }

    #[must_use]
    pub fn next_change_section(&self, config: &Config, clock: Clock) -> Section {
        Section::shell(
            NEXT_CHANGE_TITLE,
            self,
            config,
            clock,
            |schedule, _config, clock| {
                SectionBody::from(dictionary_table(next_change_rows(schedule, clock.local())))
            },
        )
    }

    pub(super) const fn face_icon(&self) -> Phosphor {
        adherence_glyph(self.schedule_adherence)
    }
}

pub(super) const fn adherence_glyph(schedule_adherence: QuietScheduleAdherence) -> Phosphor {
    match schedule_adherence {
        QuietScheduleAdherence::Followed => Phosphor::ClockUser(Weight::Fill),
        QuietScheduleAdherence::Ignored => Phosphor::ClockUser(Weight::Regular),
    }
}

fn next_change_rows(schedule: &QuietScheduleControl, now: DateTime<Local>) -> Vec<LabeledValue> {
    let manual = schedule
        .manual_at(now)
        .map(|_| LabeledValue::new("Set", "by hand, until the schedule next changes"));
    let upcoming = schedule.next_change(now).map(|at| {
        let label = match schedule.phase {
            QuietPhase::Active => "Quiet until",
            QuietPhase::Inactive => "Quiet from",
        };
        [
            LabeledValue::new(
                label,
                ValueCell::Time {
                    at: at.with_timezone(&Utc),
                    format: LocalizedTimeFormat::TimeOfDay,
                },
            ),
            LabeledValue::new("In", ValueCell::duration(at - now)),
        ]
    });
    manual
        .into_iter()
        .chain(upcoming.into_iter().flatten())
        .collect()
}
