use std::{env, path::PathBuf};

use futures::{Stream, StreamExt, stream, stream::FusedStream};

use crate::{
    PushedSource, Source,
    backing_service_availability::Availability,
    screen_brightness_color::solar_switch_schedule::ColorMode,
    source_loops::ChangeTriggerStreams,
    system_protocol_clients::{
        inotify_directory_changes::{WatchTarget, changes},
        shell_command_output::{self, WatchedCommandError},
    },
};

#[derive(Debug, Clone, PartialEq)]
pub struct DarkMode {
    pub color_mode: ColorMode,
}

#[derive(Debug, Clone, Hash)]
pub struct DarkModeSource;

impl Source for DarkModeSource {
    type Value = DarkMode;
    type SourceError = WatchedCommandError;

    const NAME: &'static str = "Color scheme";

    fn gate(&self) -> impl Stream<Item = Result<(), Self::SourceError>> + Send + 'static + use<> {
        stream::once(shell_command_output::program_availability("umbra")).map(|availability| {
            match availability {
                Availability::Available => Ok(()),
                Availability::Unavailable => {
                    Err(WatchedCommandError::Command(
                        shell_command_output::Error::NotInstalled {
                            program: "umbra".to_owned(),
                        },
                    ))
                }
                .map(|_: DarkMode| ()),
            }
        })
    }
}

impl PushedSource for DarkModeSource {
    fn pushed_values(
        self,
    ) -> impl FusedStream<Item = Result<DarkMode, Self::SourceError>> + Send + 'static {
        changes(mode_file().map(WatchTarget::File).into_iter().collect())
            .triggered_rereads(DarkMode::read)
            .fuse()
    }
}

impl DarkMode {
    async fn read() -> Result<Self, WatchedCommandError> {
        let mode = shell_command_output::output("umbra", &["get"]).await?;
        Ok(DarkMode {
            color_mode: match mode.trim() {
                "dark" => ColorMode::Dark,
                _ => ColorMode::Light,
            },
        })
    }
}

fn mode_file() -> Option<PathBuf> {
    let state_home = env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .or_else(|| env::home_dir().map(|home| home.join(".local/state")))?;
    Some(state_home.join("umbra/mode.env"))
}
