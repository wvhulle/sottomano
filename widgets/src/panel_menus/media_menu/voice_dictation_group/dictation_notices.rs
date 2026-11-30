use notulist_client::DictationPhase;
use sottomano_system_readings::desktop_notifications::spec_categories::NotificationCategory;
use sottomano_toml_config::event_sounds::DictationSounds;

use super::VoiceDictationInteraction;
use crate::{
    glyph_icons::phosphor::{Phosphor, Weight},
    group_indicators::{
        indicator_group_content::IndicatorGroupExpansionMessage,
        indicator_group_identity::IndicatorGroupFamily,
    },
    notification_toasts::shell_notice::ShellNotice,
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
        VoiceDictationInteraction::Expansion(IndicatorGroupExpansionMessage::Expand),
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

#[cfg(test)]
mod tests {
    use notulist_client::DictationPhase;
    use sottomano_toml_config::event_sounds::DictationSounds;

    use super::dictation_notices;

    fn summaries(previous: &DictationPhase, current: &DictationPhase) -> Vec<&'static str> {
        dictation_notices(previous, current, &DictationSounds::default())
            .into_iter()
            .map(|notice| notice.summary_text)
            .collect()
    }

    #[test]
    fn starting_and_stopping_each_raise_one_notice() {
        assert_eq!(
            summaries(&DictationPhase::Idle, &DictationPhase::Listening),
            ["Dictation listening"]
        );
        assert_eq!(
            summaries(&DictationPhase::Listening, &DictationPhase::Finishing),
            ["Dictation stopped"]
        );
    }

    #[test]
    fn finishing_back_to_idle_and_loading_stay_silent() {
        assert!(summaries(&DictationPhase::Finishing, &DictationPhase::Idle).is_empty());
        assert!(summaries(&DictationPhase::LoadingModel, &DictationPhase::Idle).is_empty());
    }
}
