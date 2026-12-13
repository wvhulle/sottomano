use chrono::Utc;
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
    QuietScheduleGroup,
    quiet_window::{QuietPhase, QuietScheduleAdherence},
};

impl ShellSource for QuietScheduleGroup {}

impl QuietScheduleGroup {
    #[must_use]
    pub fn do_not_disturb_hover_card(&self, config: &Config, clock: Clock) -> Vec<Section> {
        if next_change_rows(self, clock).is_empty() {
            return Vec::new();
        }
        vec![Section::shell(
            "Next change",
            self,
            config,
            clock,
            |schedule, _config, clock| {
                SectionBody::from(dictionary_table(next_change_rows(schedule, clock)))
            },
        )]
    }

    pub(super) fn face_icon(&self) -> Phosphor {
        match self.follow_schedule.schedule_adherence {
            QuietScheduleAdherence::Followed => Phosphor::ClockUser(Weight::Fill),
            QuietScheduleAdherence::Ignored => Phosphor::ClockUser(Weight::Regular),
        }
    }
}

fn next_change_rows(schedule: &QuietScheduleGroup, clock: Clock) -> Vec<LabeledValue> {
    let now = clock.local();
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
