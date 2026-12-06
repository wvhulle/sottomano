use iced::alignment::Horizontal;
use sottomano_surfaces::hover_cards::{
    hover_card_body::{Section, SectionTitle, dictionary_table, headed_table},
    keyed_record_table::{ColumnHeading, TableRecord},
    value_cells::LabeledValue,
};
use sottomano_system_readings::battery_power_profiles::power_profiles_daemon::{
    PerformanceDegradation, ProfileHold, ProfileStatus,
};

const HOLD_HEADINGS: [ColumnHeading; 2] = [
    ColumnHeading::titled("Profile"),
    ColumnHeading::titled("Reason").align_x(Horizontal::Left),
];

fn profile_hold_table_row(profile_hold: &ProfileHold) -> TableRecord<2> {
    TableRecord::with_cells(
        profile_hold.application_id.clone(),
        [
            profile_hold.profile.title().into(),
            profile_hold.reason.clone().into(),
        ],
    )
}

pub fn profile_status_sections(profile_status: &ProfileStatus) -> Vec<Section> {
    let mut sections = Vec::new();
    if !profile_status.holds.is_empty() {
        sections.push(Section::new(
            SectionTitle::captioned(
                "Held by",
                "Apps holding a profile until they finish; the slider follows them.",
            ),
            headed_table(
                HOLD_HEADINGS,
                profile_status.holds.iter().map(profile_hold_table_row),
            ),
        ));
    }
    if let PerformanceDegradation::Degraded { reason } = &profile_status.degraded {
        sections.push(Section::new(
            SectionTitle::captioned(
                "Performance degraded",
                "The daemon is throttling performance until this clears.",
            ),
            dictionary_table([LabeledValue::new("Reason", reason.clone())]),
        ));
    }
    sections
}
