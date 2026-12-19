use std::path::PathBuf;

use sottomano_system_readings::desktop_notifications::{
    notification_data::NotificationData, spec_hints::SoundRequest,
};
use sottomano_toml_config::{
    notification_categories::NotificationCategory,
    severity::Severity,
    toast_sound_palette::{ResolvedSound, ToastSoundPalette, UrgencyChime},
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UnplayableSound {
    ThemeSoundMissing {
        sound_name: String,
        theme_name: String,
    },
    SoundFileMissing(PathBuf),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SoundChoice {
    Silent,
    Play(PathBuf),
    Unplayable(UnplayableSound),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastSlot {
    Vacant,
    Occupied { shown_severity: Severity },
}

fn urgency_chime(data: &NotificationData) -> UrgencyChime {
    match data.severity {
        Severity::Critical => UrgencyChime::Critical,
        Severity::Warning => UrgencyChime::Warning,
        Severity::Normal if !data.actions.is_empty() => UrgencyChime::Question,
        Severity::Normal | Severity::Good => UrgencyChime::Plain,
        Severity::Quiet => UrgencyChime::Quiet,
    }
}

fn requested_sound(
    sound_request: &SoundRequest,
    palette: &ToastSoundPalette,
) -> Option<SoundChoice> {
    let choice = match sound_request {
        SoundRequest::Unspecified => return None,
        SoundRequest::Suppressed => SoundChoice::Silent,
        SoundRequest::File(sound_file) if sound_file.is_file() => {
            SoundChoice::Play(sound_file.clone())
        }
        SoundRequest::File(sound_file) => {
            SoundChoice::Unplayable(UnplayableSound::SoundFileMissing(sound_file.clone()))
        }
        SoundRequest::ThemeName(sound_name) => palette.theme.sound_file(sound_name).map_or_else(
            || {
                SoundChoice::Unplayable(UnplayableSound::ThemeSoundMissing {
                    sound_name: sound_name.clone(),
                    theme_name: palette.theme.name.clone(),
                })
            },
            SoundChoice::Play,
        ),
    };
    Some(choice)
}

fn category_sound(
    category: &NotificationCategory,
    palette: &ToastSoundPalette,
) -> Option<SoundChoice> {
    let choice = match palette.category_sounds.get(category)? {
        ResolvedSound::Silent => SoundChoice::Silent,
        ResolvedSound::File(sound_file) => SoundChoice::Play(sound_file.clone()),
    };
    Some(choice)
}

#[must_use]
pub fn sound_choice(
    data: &NotificationData,
    toast_slot: ToastSlot,
    palette: &ToastSoundPalette,
) -> SoundChoice {
    if let ToastSlot::Occupied { shown_severity } = toast_slot
        && data.severity <= shown_severity
    {
        return SoundChoice::Silent;
    }
    requested_sound(&data.sound_request, palette)
        .or_else(|| category_sound(&data.category, palette))
        .unwrap_or_else(|| {
            SoundChoice::Play(palette.urgency_file(urgency_chime(data)).to_path_buf())
        })
}

#[cfg(test)]
mod tests {
    use std::{collections::BTreeMap, env, fs, path::PathBuf};

    use sottomano_ctl::system_ids::ProcessId;
    use sottomano_toml_config::{
        event_sounds::EventSound, sound_themes::SoundThemeSearch,
        toast_sound_palette::built_in_sound_names,
    };

    use super::*;

    fn installed_theme(test_name: &str) -> PathBuf {
        let data_dir = env::temp_dir().join(format!(
            "sottomano-policy-{test_name}-{}",
            ProcessId::current()
        ));
        let stereo_dir = data_dir.join("sounds/fixture/stereo");
        fs::create_dir_all(&stereo_dir).unwrap();
        fs::write(
            data_dir.join("sounds/fixture/index.theme"),
            "[Sound Theme]\nDirectories=stereo\n",
        )
        .unwrap();
        for sound_name in built_in_sound_names().into_iter().chain(["bell"]) {
            fs::write(stereo_dir.join(format!("{sound_name}.oga")), b"").unwrap();
        }
        data_dir
    }

    fn palette(
        test_name: &str,
        overrides: &BTreeMap<NotificationCategory, EventSound>,
    ) -> ToastSoundPalette {
        let search = SoundThemeSearch::in_data_dirs(vec![installed_theme(test_name)]);
        ToastSoundPalette::resolve("fixture", overrides, &search).unwrap()
    }

    fn played_sound_name(choice: &SoundChoice) -> Option<String> {
        let SoundChoice::Play(sound_file) = choice else {
            return None;
        };
        sound_file
            .file_stem()
            .and_then(|stem| stem.to_str())
            .map(str::to_owned)
    }

    fn toast(category: NotificationCategory, severity: Severity) -> NotificationData {
        NotificationData {
            category,
            severity,
            ..NotificationData::default()
        }
    }

    #[test]
    fn an_agent_that_finished_sounds_different_from_one_waiting() {
        let palette = palette("events", &BTreeMap::new());
        let finished = sound_choice(
            &toast(NotificationCategory::AgentFinished, Severity::Normal),
            ToastSlot::Vacant,
            &palette,
        );
        let waiting = sound_choice(
            &toast(NotificationCategory::AgentWaiting, Severity::Normal),
            ToastSlot::Vacant,
            &palette,
        );
        assert_eq!(
            played_sound_name(&finished).as_deref(),
            Some("completion-success")
        );
        assert_eq!(
            played_sound_name(&waiting).as_deref(),
            Some("message-attention")
        );
    }

    #[test]
    fn a_configured_category_sound_replaces_the_built_in_one() {
        let overrides = BTreeMap::from([(
            NotificationCategory::AgentFinished,
            EventSound::theme("bell"),
        )]);
        let palette = palette("override", &overrides);
        let finished = sound_choice(
            &toast(NotificationCategory::AgentFinished, Severity::Normal),
            ToastSlot::Vacant,
            &palette,
        );
        assert_eq!(played_sound_name(&finished).as_deref(), Some("bell"));
    }

    #[test]
    fn refreshing_a_shown_toast_at_the_same_severity_is_silent() {
        let palette = palette("refresh", &BTreeMap::new());
        let refresh = toast(NotificationCategory::Unspecified, Severity::Critical);
        let shown = ToastSlot::Occupied {
            shown_severity: Severity::Critical,
        };
        assert_eq!(sound_choice(&refresh, shown, &palette), SoundChoice::Silent);
    }
}
