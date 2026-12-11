use std::process::Command;

use sottomano_system_readings::blocking_background_work::blocking;

use crate::desktop_notifications::alert_sound_policy::{SoundChoice, UnplayableSound};

const PLAYER: &str = "pw-play";

pub fn play(sound_choice: SoundChoice, program: String) -> impl Future<Output = ()> + use<> {
    blocking("notification sound", move || {
        let sound_file = match sound_choice {
            SoundChoice::Silent => return,
            SoundChoice::Play(sound_file) => sound_file,
            SoundChoice::Unplayable(UnplayableSound::ThemeSoundMissing {
                sound_name,
                theme_name,
            }) => {
                tracing::error!(
                    program,
                    sound_name,
                    theme_name,
                    "alert sounds: the toast asked for a sound the sound theme does not have"
                );
                return;
            }
            SoundChoice::Unplayable(UnplayableSound::SoundFileMissing(sound_file)) => {
                tracing::error!(
                    program,
                    path = %sound_file.display(),
                    "alert sounds: the toast asked for a sound file that does not exist"
                );
                return;
            }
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
