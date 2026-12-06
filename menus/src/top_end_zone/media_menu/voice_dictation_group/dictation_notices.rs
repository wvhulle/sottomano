use notulist_client::DictationPhase;
use sottomano_surfaces::{
    glyph_icons::phosphor::{Phosphor, Weight},
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity},
};
use sottomano_system_readings::desktop_notifications::spec_categories::NotificationCategory;
use sottomano_toml_config::event_sounds::DictationSounds;

use crate::group_indicators::{
    group_notices::ShellNotice, indicator_group_interaction::IndicatorGroupInteraction,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DictationActivity {
    Listening,
    Failed,
    Quiet,
}

impl From<&DictationPhase> for DictationActivity {
    fn from(phase: &DictationPhase) -> Self {
        match phase {
            DictationPhase::Listening => DictationActivity::Listening,
            DictationPhase::StoppedByError(_) => DictationActivity::Failed,
            DictationPhase::LoadingModel | DictationPhase::Idle | DictationPhase::Finishing => {
                DictationActivity::Quiet
            }
        }
    }
}

fn dictation_notice(summary_text: &'static str, glyph: Phosphor) -> ShellNotice {
    ShellNotice::new(
        IndicatorGroupFamily::VoiceDictation,
        glyph.into(),
        summary_text,
        NotificationCategory::Unspecified,
        IndicatorGroupInteraction::expand_group(IndicatorGroupIdentity::sole(
            IndicatorGroupFamily::VoiceDictation,
        )),
    )
}

pub(super) fn dictation_notices(
    previous: &DictationPhase,
    current: &DictationPhase,
    sounds: &DictationSounds,
) -> Vec<ShellNotice> {
    let previous_activity = DictationActivity::from(previous);
    let current_activity = DictationActivity::from(current);
    if previous_activity == current_activity {
        return Vec::new();
    }
    let notice = match current_activity {
        DictationActivity::Listening => {
            dictation_notice("Dictation listening", Phosphor::Record(Weight::Regular))
                .with_sound(&sounds.listening)
        }
        DictationActivity::Failed => {
            dictation_notice("Dictation failed", Phosphor::Microphone(Weight::Regular))
                .with_sound(&sounds.failed)
        }
        DictationActivity::Quiet if previous_activity == DictationActivity::Listening => {
            dictation_notice("Dictation stopped", Phosphor::Microphone(Weight::Regular))
                .with_sound(&sounds.finished)
        }
        DictationActivity::Quiet => return Vec::new(),
    };
    vec![notice]
}
