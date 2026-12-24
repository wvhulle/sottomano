mod audio_connect_failures;

use futures::{Stream, StreamExt, future::ready, stream};
pub use sottomano_pipewire_session::{
    AppCapture, ApplicationName, AppliedChange, AudioGraph, AudioNodeName, CapturedMedium,
    ChannelLevels, Commands, DaemonProcess, DefaultCandidate, DefaultChannel, DefaultStanding,
    DeviceDescription, DeviceFlow, GraphChange, LevelChangeFailure, LevelRequest, LevelTarget,
    MuteState, OutputKind, Peaks, PipewireLoopGone, ProcessId, SPECTRUM_BANDS, UnchosenDefaults,
    WindowAudio, WindowCapture, WindowSpectra, WindowSpectrum,
};
use sottomano_pipewire_session::{SessionEvent, session_events};

pub use self::audio_connect_failures::AudioConnectError;
use crate::{
    ReadCadence, Source,
    backing_service_availability::{Availability, AvailabilityStreams},
    system_protocol_clients::inotify_file_presence::path_present,
};

#[derive(Debug, Clone)]
pub enum AudioEvent {
    Connected(Commands),
    Changed(GraphChange),
    Disconnected,
}

pub fn connection_events() -> impl Stream<Item = Result<AudioEvent, AudioConnectError>> + Send {
    socket_present().while_available(
        || {
            session_events().map(|session_event| match session_event {
                SessionEvent::Connected(commands) => Ok(AudioEvent::Connected(commands)),
                SessionEvent::Changed(graph_change) => Ok(AudioEvent::Changed(graph_change)),
                SessionEvent::Ended => Ok(AudioEvent::Disconnected),
                SessionEvent::ConnectFailed(connect_failure) => {
                    Err(AudioConnectError::from(connect_failure))
                }
            })
        },
        || Ok(AudioEvent::Disconnected),
    )
}

fn socket_present() -> impl Stream<Item = Availability> + Send {
    let socket = sottomano_pipewire_session::socket_path()
        .inspect_err(|error| tracing::warn!(error = %error, "audio: no pipewire socket path"))
        .ok();
    stream::iter(socket).flat_map(path_present)
}

#[derive(Debug, Clone, Hash)]
pub struct AudioGraphSource;

impl Source for AudioGraphSource {
    type Value = AudioGraph;
    type SourceError = AudioConnectError;

    const NAME: &'static str = "Audio connection";

    fn gate(&self) -> impl Stream<Item = Result<(), Self::SourceError>> + Send + 'static + use<> {
        socket_present().map(|availability| match availability {
            Availability::Available => Ok(()),
            Availability::Unavailable => Err(AudioConnectError::SocketMissing),
        })
    }

    fn read_values(
        self,
    ) -> impl Stream<Item = Result<AudioGraph, Self::SourceError>> + Send + 'static {
        session_events()
            .scan(AudioGraph::default(), |graph, session_event| {
                let next = match session_event {
                    SessionEvent::Connected(_) => None,
                    SessionEvent::Changed(graph_change) => {
                        graph.apply(graph_change);
                        Some(Ok(graph.clone()))
                    }
                    SessionEvent::Ended => {
                        *graph = AudioGraph::default();
                        Some(Err(AudioConnectError::Disconnected))
                    }
                    SessionEvent::ConnectFailed(connect_failure) => {
                        Some(Err(AudioConnectError::from(connect_failure)))
                    }
                };
                ready(Some(next))
            })
            .filter_map(ready)
            .fuse()
    }

    fn read_cadence(_value: &Self::Value) -> ReadCadence {
        ReadCadence::Pushed
    }
}
