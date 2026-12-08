use std::iter::once;

use sottomano_surfaces::hover_cards::{
    hover_card_body::{Caption, SectionBody, SectionContent, dictionary_table},
    value_cells::LabeledValue,
};
use sottomano_system_readings::battery_power_profiles::power_profiles_daemon::{
    PerformanceDegradation, ProfileStatus,
};

pub fn profile_status_section(profile_status: &ProfileStatus, active: LabeledValue) -> SectionBody {
    let holds = profile_status.holds.iter().map(|hold| {
        LabeledValue::new(
            hold.application_id.clone(),
            format!("holds {}: {}", hold.profile.title(), hold.reason),
        )
    });
    let degraded = match &profile_status.degraded {
        PerformanceDegradation::Degraded { reason } => {
            Some(LabeledValue::new("Performance degraded", reason.clone()))
        }
        PerformanceDegradation::FullPerformance => None,
    };
    SectionBody {
        caption: Caption::Captioned(
            "Lower profiles trade speed for less power draw, heat and fan noise; apps can hold a \
             profile until they finish."
                .into(),
        ),
        content: SectionContent::Table(dictionary_table(once(active).chain(holds).chain(degraded))),
    }
}
