use std::{path::PathBuf, process::Command};

use sottomano_system_readings::blocking_background_work::blocking;

use crate::desktop_notifications::alert_sound_policy::SoundChoice;

const PLAYER: &str = "pw-play";

fn find_theme_sound(sound_theme: &str, sound_name: &str) -> Option<PathBuf> {
    freedesktop_sound::lookup(sound_name)
        .with_cache()
        .with_theme(sound_theme)
        .find()
}

const FALLBACK_SOUND_NAME: &str = "message";

pub fn play(sound_choice: SoundChoice, sound_theme: &str) -> impl Future<Output = ()> + use<> {
    let sound_theme = sound_theme.to_owned();
    blocking("notification sound", move || {
        let Some(sound_file) = resolve(sound_choice, &sound_theme) else {
            return;
        };
        match Command::new(PLAYER).arg(&sound_file).status() {
            Ok(exit_status) if exit_status.success() => {}
            Ok(exit_status) => tracing::warn!(
                path = %sound_file.display(),
                status = %exit_status,
                "alert sounds: player failed"
            ),
            Err(spawn_failure) => tracing::warn!(
                path = %sound_file.display(),
                error = %spawn_failure,
                "alert sounds: cannot start the player"
            ),
        }
    })
}

fn resolve(sound_choice: SoundChoice, sound_theme: &str) -> Option<PathBuf> {
    match sound_choice {
        SoundChoice::Silent => None,
        SoundChoice::RequestedFile(sound_file) if sound_file.exists() => Some(sound_file),
        SoundChoice::RequestedFile(_) => find_theme_sound(sound_theme, FALLBACK_SOUND_NAME),
        SoundChoice::RequestedThemeSound(sound_name) => find_theme_sound(sound_theme, &sound_name)
            .or_else(|| find_theme_sound(sound_theme, FALLBACK_SOUND_NAME)),
        SoundChoice::PolicyThemeSounds(sound_names) => sound_names
            .iter()
            .find_map(|sound_name| find_theme_sound(sound_theme, sound_name))
            .or_else(|| find_theme_sound(sound_theme, FALLBACK_SOUND_NAME)),
    }
}
