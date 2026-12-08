use chrono::Utc;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, SectionBadge, SectionBody, dictionary_table},
        value_cells::{LabeledValue, ValueCell},
    },
    localized_text::localized_time::LocalizedTimeFormat,
};

use super::{
    QuietScheduleGroup,
    quiet_window::{QuietPhase, QuietScheduleAdherence},
};

impl QuietScheduleGroup {
    #[must_use]
    pub fn do_not_disturb_hover_card(&self, clock: Clock) -> Vec<Section> {
        let now = clock.local();
        let manual = self
            .manual_at(now)
            .map(|_| LabeledValue::new("Set", "by hand, until the schedule next changes"));
        let upcoming = self.next_change(now).map(|at| {
            let label = match self.phase {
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
        let change_rows: Vec<LabeledValue> = manual
            .into_iter()
            .chain(upcoming.into_iter().flatten())
            .collect();
        if change_rows.is_empty() {
            return Vec::new();
        }
        vec![Section {
            title: "Next change",
            badge: SectionBadge::ShellBuilt,
            body: SectionBody::from(dictionary_table(change_rows)),
        }]
    }

    pub(super) fn face_icon(&self) -> Phosphor {
        match self.follow_schedule.schedule_adherence {
            QuietScheduleAdherence::Followed => Phosphor::ClockUser(Weight::Fill),
            QuietScheduleAdherence::Ignored => Phosphor::ClockUser(Weight::Regular),
        }
    }
}
