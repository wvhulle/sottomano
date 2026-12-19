use iced::Subscription;
use sottomano_surfaces::{
    hover_cards::latest_source_value::LatestSourceValue, window_list::window_sounds::WindowSounds,
};
use sottomano_system_readings::media_playback_audio::pipewire_audio::{
    self, AppliedChange, AudioConnectError, AudioEvent, AudioGraph, Commands, GraphChange,
    LevelChangeFailure, LevelRequest, LevelTarget, ProcessId,
};
use sottomano_toml_config::{Config, element_visibility::ElementVisibility};

#[derive(Clone)]
pub enum PipewireCommandLink {
    Disconnected,
    Connected(Commands),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum VolumeWriteFailure {
    #[error("pipewire is not connected")]
    Disconnected,
    #[error("the audio graph has not arrived yet")]
    GraphMissing,
    #[error(transparent)]
    Rejected(#[from] LevelChangeFailure),
}

pub struct AudioSession {
    pub graph: LatestSourceValue<AudioGraph>,
    pub command_link: PipewireCommandLink,
}

impl Default for AudioSession {
    fn default() -> Self {
        Self {
            graph: LatestSourceValue::default(),
            command_link: PipewireCommandLink::Disconnected,
        }
    }
}

#[derive(Debug, Clone)]
pub enum AudioSessionMessage {
    Connected(Commands),
    Changed(GraphChange),
    Disconnected,
    ConnectFailed(AudioConnectError),
}

impl AudioSession {
    pub fn update(&mut self, message: AudioSessionMessage, config: &Config) -> AppliedChange {
        match message {
            AudioSessionMessage::Connected(commands) => {
                self.command_link = PipewireCommandLink::Connected(commands);
                AppliedChange::Restructured
            }
            AudioSessionMessage::Changed(graph_change) => {
                let applied_change = self
                    .graph
                    .receive_pushed_change(|graph| graph.apply(graph_change));
                if applied_change == AppliedChange::Restructured {
                    self.follow_spectra(config);
                }
                applied_change
            }
            AudioSessionMessage::Disconnected => {
                self.command_link = PipewireCommandLink::Disconnected;
                self.graph
                    .receive_pushed(Err(AudioConnectError::Disconnected));
                AppliedChange::Restructured
            }
            AudioSessionMessage::ConnectFailed(connect_failure) => {
                self.command_link = PipewireCommandLink::Disconnected;
                self.graph.receive_pushed(Err(connect_failure));
                AppliedChange::Restructured
            }
        }
    }

    pub fn subscription() -> Subscription<AudioSessionMessage> {
        Subscription::run(pipewire_audio::connection_events).map(|event| match event {
            Some(Ok(AudioEvent::Connected(commands))) => AudioSessionMessage::Connected(commands),
            Some(Ok(AudioEvent::Changed(graph_change))) => {
                AudioSessionMessage::Changed(graph_change)
            }
            Some(Err(connect_failure)) => AudioSessionMessage::ConnectFailed(connect_failure),
            None => AudioSessionMessage::Disconnected,
        })
    }

    fn follow_spectra(&self, config: &Config) {
        let PipewireCommandLink::Connected(commands) = &self.command_link else {
            return;
        };
        let Some(graph) = self.graph.get() else {
            return;
        };
        match config.output_windows.audio_waveform {
            ElementVisibility::Shown => commands.follow_spectra(graph),
            ElementVisibility::Hidden => commands.release_spectra(),
        }
        .inspect_err(|error| tracing::debug!(error = %error, "audio: spectra not followed"))
        .ok();
    }

    pub fn change_level(
        &self,
        level_target: LevelTarget,
        level_request: LevelRequest,
    ) -> Result<i64, VolumeWriteFailure> {
        let PipewireCommandLink::Connected(commands) = &self.command_link else {
            return Err(VolumeWriteFailure::Disconnected);
        };
        let graph = self.graph.get().ok_or(VolumeWriteFailure::GraphMissing)?;
        Ok(commands.change_level(graph, level_target, level_request)?)
    }

    pub fn toggle_mute(&self, level_target: LevelTarget) {
        if let Err(write_failure) = self.change_level(level_target, LevelRequest::ToggleMute) {
            tracing::warn!(error = %write_failure, "audio: mute not toggled");
        }
    }

    pub fn toggle_window_mute(&self, pid: i32) {
        self.toggle_mute(LevelTarget::AppStreams(ProcessId(pid)));
    }

    #[must_use]
    pub fn window_sounds(&self) -> Option<WindowSounds<'_>> {
        self.graph.get().map(|graph| WindowSounds { graph })
    }
}
