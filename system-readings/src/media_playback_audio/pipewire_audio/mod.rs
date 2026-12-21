use futures::stream::FusedStream;
mod audio_connect_failures;

use futures::{Stream, StreamExt, TryFutureExt, future::ready, stream};
pub use sottomano_pipewire_session::{
    AppCapture, ApplicationName, AppliedChange, AudioGraph, CapturedMedium, ChannelLevels,
    Commands, DefaultChannel, DeviceDescription, GraphChange, LevelChangeFailure, LevelRequest,
    LevelTarget, MuteState, OutputKind, Peaks, PipewireLoopGone, ProcessId, SPECTRUM_BANDS,
    WindowAudio, WindowCapture, WindowSpectra, WindowSpectrum,
};

pub use self::audio_connect_failures::AudioConnectError;
use crate::{
    PushedSource, Source,
    backing_service_availability::{Availability, AvailabilityStreams},
    system_protocol_clients::inotify_file_presence::path_present,
};

#[derive(Debug, Clone)]
pub enum AudioEvent {
    Connected(Commands),
    Changed(GraphChange),
}

pub fn connection_events()
-> impl Stream<Item = Option<Result<AudioEvent, AudioConnectError>>> + Send {
    socket_present().while_available(|| connect().try_flatten_stream().map(Some), || None)
}

fn socket_present() -> impl Stream<Item = Availability> + Send {
    let socket = sottomano_pipewire_session::socket_path()
        .inspect_err(|error| tracing::warn!(error = %error, "audio: no pipewire socket path"))
        .ok();
    stream::iter(socket).flat_map(path_present)
}

async fn connect()
-> Result<impl Stream<Item = Result<AudioEvent, AudioConnectError>>, AudioConnectError> {
    let session = sottomano_pipewire_session::connect().await?;
    Ok(stream::iter([AudioEvent::Connected(session.commands)])
        .chain(session.changes.map(AudioEvent::Changed))
        .map(Ok))
}

impl Source for AudioGraph {
    type SourceError = AudioConnectError;
    type SourceInputs = ();

    const NAME: &'static str = "Audio connection";

    fn gate(
        (): &Self::SourceInputs,
    ) -> impl Stream<Item = Result<(), Self::SourceError>> + Send + 'static + use<> {
        socket_present().map(|availability| match availability {
            Availability::Available => Ok(()),
            Availability::Unavailable => Err(AudioConnectError::SocketMissing),
        })
    }
}

impl PushedSource for AudioGraph {
    fn pushed_values(
        (): Self::SourceInputs,
    ) -> impl FusedStream<Item = Result<Self, Self::SourceError>> + Send + 'static {
        connect()
            .try_flatten_stream()
            .scan(AudioGraph::default(), |graph, event| {
                let next = match event {
                    Ok(AudioEvent::Changed(graph_change)) => {
                        graph.apply(graph_change);
                        Some(Ok(graph.clone()))
                    }
                    Ok(AudioEvent::Connected(_)) => None,
                    Err(connect_failure) => Some(Err(connect_failure)),
                };
                ready(Some(next))
            })
            .filter_map(ready)
            .fuse()
    }
}
