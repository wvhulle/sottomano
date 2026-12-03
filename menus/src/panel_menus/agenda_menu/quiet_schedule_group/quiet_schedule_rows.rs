use chrono::Utc;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::IndicatorGroupFamily,
    localized_text::localized_time::LocalizedTimeFormat,
    shell_theme::indicator_state::{Activity, IndicatorState},
};
use sottomano_toml_config::{Config, severity::Severity};

use super::{
    QuietScheduleGroup, QuietScheduleMessage, QuietSlider,
    quiet_window::{QuietPhase, QuietScheduleAdherence},
};
use crate::group_indicators::{
    group_indicator::GroupIndicator,
    indicator_group_content::{IndicatorGroupContent, IndicatorListing},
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
        vec![Section::new(
            "Next change",
            dictionary_table(manual.into_iter().chain(upcoming.into_iter().flatten())),
        )]
    }

    pub fn group_content<'view>(
        &'view self,
        config: &'view Config,
    ) -> IndicatorGroupContent<'view> {
        IndicatorGroupContent::expandable(
            IndicatorGroupFamily::QuietSchedule,
            GroupIndicator::glyph_only(
                IndicatorGroupFamily::QuietSchedule.title(),
                self.face_icon().into(),
                IndicatorState {
                    activity: Activity::On,
                    severity: Severity::Normal,
                },
            ),
            &self.expansion,
            QuietScheduleMessage::Expansion,
            IndicatorListing::Listed(Vec::from([
                self.follow_schedule_row(),
                self.quiet_slider_row(config, QuietSlider::Start),
                self.quiet_slider_row(config, QuietSlider::End),
                self.quiet_slider_row(config, QuietSlider::ScreenOff),
            ])),
        )
    }

    fn face_icon(&self) -> Phosphor {
        match self.schedule_adherence {
            QuietScheduleAdherence::Followed => Phosphor::ClockUser(Weight::Fill),
            QuietScheduleAdherence::Ignored => Phosphor::ClockUser(Weight::Regular),
        }
    }
}
