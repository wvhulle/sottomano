mod audio_graph;
mod channel_values;
#[cfg(feature = "fixtures")]
pub mod fixture_changes;
mod level_pods;
mod level_resolution;
mod object_listeners;
mod object_props;
mod output_device_kind;
mod peak_meters;
mod session_driver;
mod spectrum_taps;

use std::{
    env, fmt, io,
    path::PathBuf,
    pin::Pin,
    sync::mpsc::channel as loop_channel,
    task::{Context, Poll},
    thread,
};

use futures::{Stream, StreamExt, stream};
use pipewire::{
    channel::{Receiver as CommandReceiver, Sender as CommandSender, channel as command_channel},
    context::ContextRc,
    core::{CoreRc, Info as CoreInfo, PW_ID_CORE},
    keys,
    loop_::Timeout,
    main_loop::MainLoopRc,
    properties::properties,
    registry::RegistryRc,
};
use tokio::sync::{
    mpsc::{UnboundedSender, unbounded_channel},
    oneshot,
};
use tokio_stream::wrappers::UnboundedReceiverStream;

use self::{
    audio_graph::Change,
    level_resolution::ResolvedLevelChange,
    object_listeners::Proxies,
    object_props::{ClientProps, decoded_props},
    session_driver::{GraphEnumeration, LoopFlow, LoopMessage, PipewireDriver, forward},
    spectrum_taps::{SpectrumTaps, SpectrumTargets},
};
pub use self::{
    audio_graph::{
        AppCapture, AppliedChange, AudioGraph, AudioNodeName, CapturedMedium, DaemonProcess,
        DefaultCandidate, DefaultStanding, GraphChange, WindowCapture,
    },
    channel_values::{
        ChannelLevels, DefaultChannel, DeviceDescription, MuteState, UnchosenDefaults, WindowAudio,
    },
    object_props::{ApplicationName, GlobalId, ObjectSerial, ProcessId},
    output_device_kind::OutputKind,
    peak_meters::Peaks,
    spectrum_taps::{SPECTRUM_BANDS, WindowSpectra, WindowSpectrum},
};

const DEFAULT_REMOTE: &str = "pipewire-0";
const APPLICATION_ID: &str = "sottomano";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum DeviceFlow {
    Output,
    Input,
}

impl DeviceFlow {
    fn label(self) -> &'static str {
        match self {
            DeviceFlow::Output => "sink",
            DeviceFlow::Input => "source",
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub enum LevelTarget {
    DefaultSink,
    DefaultSource,
    AppStreams(ProcessId),
    AppRecording(ProcessId),
}

#[derive(Debug, Clone, Copy)]
pub enum LevelRequest {
    SetVolume(i64),
    AdjustVolume(i64),
    ToggleMute,
}

enum Command {
    WriteLevels(ResolvedLevelChange),
    ChooseDefault(DefaultChoice),
    TapSpectra(SpectrumTargets),
    Stop,
}

struct DefaultChoice {
    flow: DeviceFlow,
    node_name: AudioNodeName,
}

type SessionEvents = UnboundedSender<GraphChange>;

fn publish_change(events: &SessionEvents, change: Change) {
    events
        .send(GraphChange::from(change))
        .inspect_err(|_| tracing::debug!("pipewire: nobody follows the session events any more"))
        .ok();
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the pipewire loop is gone")]
pub struct PipewireLoopGone;

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum LevelChangeFailure {
    #[error("no device or stream takes this level change")]
    NothingToChange,
    #[error(transparent)]
    LoopGone(#[from] PipewireLoopGone),
}

#[derive(Clone)]
pub struct Commands {
    sender: CommandSender<Command>,
}

impl fmt::Debug for Commands {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Commands")
    }
}

impl Commands {
    fn send(&self, command: Command) -> Result<(), PipewireLoopGone> {
        self.sender.send(command).map_err(|_| PipewireLoopGone)
    }

    pub fn change_level(
        &self,
        graph: &AudioGraph,
        level_target: LevelTarget,
        level_request: LevelRequest,
    ) -> Result<i64, LevelChangeFailure> {
        let resolved_change = graph
            .resolve_level_change(level_target, level_request)
            .ok_or(LevelChangeFailure::NothingToChange)?;
        let percent = resolved_change.percent;
        self.send(Command::WriteLevels(resolved_change))?;
        Ok(percent)
    }

    pub fn choose_default(
        &self,
        flow: DeviceFlow,
        node_name: AudioNodeName,
    ) -> Result<(), PipewireLoopGone> {
        self.send(Command::ChooseDefault(DefaultChoice { flow, node_name }))
    }

    pub fn follow_spectra(&self, graph: &AudioGraph) -> Result<(), PipewireLoopGone> {
        self.send(Command::TapSpectra(graph.spectrum_targets()))
    }

    pub fn release_spectra(&self) -> Result<(), PipewireLoopGone> {
        self.send(Command::TapSpectra(SpectrumTargets::default()))
    }
}

struct SessionChanges {
    received: UnboundedReceiverStream<GraphChange>,
    commands: Commands,
}

impl Stream for SessionChanges {
    type Item = GraphChange;

    fn poll_next(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Option<GraphChange>> {
        self.get_mut().received.poll_next_unpin(context)
    }
}

impl Drop for SessionChanges {
    fn drop(&mut self) {
        self.commands
            .send(Command::Stop)
            .inspect_err(|error| tracing::debug!(error = %error, "pipewire: no loop left to stop"))
            .ok();
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum PipewireRefusal {
    #[error("creation failed")]
    CreationFailed,
    #[error("out of memory")]
    NoMemory,
    #[error("wrong proxy type")]
    WrongProxyType,
    #[error("SPA operation failed")]
    SpaOperationFailed,
}

impl From<pipewire::Error> for PipewireRefusal {
    fn from(pipewire_error: pipewire::Error) -> Self {
        match pipewire_error {
            pipewire::Error::CreationFailed => Self::CreationFailed,
            pipewire::Error::NoMemory => Self::NoMemory,
            pipewire::Error::WrongProxyType => Self::WrongProxyType,
            pipewire::Error::SpaError(_) => Self::SpaOperationFailed,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum SessionConnectError {
    #[error("cannot start the pipewire thread: {0:?}")]
    ThreadNotStarted(io::ErrorKind),
    #[error("pipewire thread ended before connecting")]
    ThreadEndedBeforeConnecting,
    #[error("pipewire refused the connection: {0}")]
    Refused(PipewireRefusal),
}

struct ConnectedSession {
    commands: Commands,
    changes: SessionChanges,
}

pub fn socket_path() -> io::Result<PathBuf> {
    let Some(directory) =
        env::var_os("PIPEWIRE_RUNTIME_DIR").or_else(|| env::var_os("XDG_RUNTIME_DIR"))
    else {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "neither PIPEWIRE_RUNTIME_DIR nor XDG_RUNTIME_DIR is set",
        ));
    };
    let remote = env::var_os("PIPEWIRE_REMOTE").unwrap_or_else(|| DEFAULT_REMOTE.into());
    Ok(PathBuf::from(directory).join(remote))
}

async fn connect() -> Result<ConnectedSession, SessionConnectError> {
    let (events, received_events) = unbounded_channel();
    let (command_sender, requests) = command_channel::<Command>();
    let (connected, pipewire_connected) = oneshot::channel();
    thread::Builder::new()
        .name("pipewire-session".to_owned())
        .spawn(move || run(events, requests, connected))
        .map_err(|spawn_failure| SessionConnectError::ThreadNotStarted(spawn_failure.kind()))?;
    pipewire_connected
        .await
        .map_err(|_| SessionConnectError::ThreadEndedBeforeConnecting)?
        .map_err(|open_failure| {
            SessionConnectError::Refused(PipewireRefusal::from(open_failure))
        })?;
    let commands = Commands {
        sender: command_sender,
    };
    Ok(ConnectedSession {
        commands: commands.clone(),
        changes: SessionChanges {
            received: UnboundedReceiverStream::new(received_events),
            commands,
        },
    })
}

pub enum SessionEvent {
    Connected(Commands),
    Changed(GraphChange),
    Ended,
    ConnectFailed(SessionConnectError),
}

enum SessionPhase {
    Connecting,
    Following(SessionChanges),
    Failed,
}

pub fn session_events() -> impl Stream<Item = SessionEvent> + Send + 'static {
    stream::unfold(SessionPhase::Connecting, |session_phase| async move {
        match session_phase {
            SessionPhase::Connecting => match connect().await {
                Ok(ConnectedSession { commands, changes }) => Some((
                    SessionEvent::Connected(commands),
                    SessionPhase::Following(changes),
                )),
                Err(connect_failure) => Some((
                    SessionEvent::ConnectFailed(connect_failure),
                    SessionPhase::Failed,
                )),
            },
            SessionPhase::Following(mut changes) => match changes.next().await {
                Some(graph_change) => Some((
                    SessionEvent::Changed(graph_change),
                    SessionPhase::Following(changes),
                )),
                None => Some((SessionEvent::Ended, SessionPhase::Connecting)),
            },
            SessionPhase::Failed => None,
        }
    })
}

struct PipewireConnection {
    main_loop: MainLoopRc,
    core: CoreRc,
    registry: RegistryRc,
}

impl PipewireConnection {
    fn open() -> Result<Self, pipewire::Error> {
        let main_loop = MainLoopRc::new(None)?;
        let client_identity = properties! {
            *keys::APP_NAME => "Sottomano",
            *keys::APP_ID => APPLICATION_ID,
            *keys::APP_ICON_NAME => APPLICATION_ID,
        };
        let core = ContextRc::new(&main_loop, Some(client_identity))?.connect_rc(None)?;
        let registry = core.get_registry_rc()?;
        Ok(Self {
            main_loop,
            core,
            registry,
        })
    }
}

fn run(
    events: SessionEvents,
    requests: CommandReceiver<Command>,
    connected: oneshot::Sender<Result<(), pipewire::Error>>,
) {
    pipewire::init();
    let PipewireConnection {
        main_loop,
        core,
        registry,
    } = match PipewireConnection::open() {
        Ok(pipewire) => pipewire,
        Err(open_failure) => {
            connected
                .send(Err(open_failure))
                .inspect_err(|_| tracing::debug!("pipewire: nobody awaits the connection"))
                .ok();
            return;
        }
    };
    let (loop_messages, received_messages) = loop_channel();
    let _meters = peak_meters::attach(&core, &events);
    let _attached_requests = requests.attach(main_loop.loop_(), {
        let loop_messages = loop_messages.clone();
        move |command: Command| forward(&loop_messages, LoopMessage::Commanded(command))
    });
    let _core_listener = core
        .add_listener_local()
        .info({
            let events = events.clone();
            move |info: &CoreInfo| {
                if let Some(ClientProps {
                    process_id: Some(process),
                    ..
                }) = info
                    .props()
                    .and_then(|props| decoded_props::<ClientProps>(props, "core info"))
                {
                    publish_change(&events, Change::DaemonKnown(process));
                }
            }
        })
        .error({
            let loop_messages = loop_messages.clone();
            move |id, _, result_code, message| {
                if id == PW_ID_CORE
                    && io::Error::from_raw_os_error(-result_code).kind()
                        == io::ErrorKind::BrokenPipe
                {
                    tracing::info!(message, "pipewire: daemon went away");
                    forward(&loop_messages, LoopMessage::DaemonGone);
                    return;
                }
                tracing::debug!(
                    id,
                    result_code,
                    message,
                    "pipewire: object reported an error"
                );
            }
        })
        .done({
            let loop_messages = loop_messages.clone();
            move |_, finished| forward(&loop_messages, LoopMessage::SyncDone(finished))
        })
        .register();
    let _registry_listener = registry
        .add_listener_local()
        .global({
            let loop_messages = loop_messages.clone();
            move |global| forward(&loop_messages, LoopMessage::GlobalAdded(global.to_owned()))
        })
        .global_remove({
            let loop_messages = loop_messages.clone();
            move |id| {
                forward(
                    &loop_messages,
                    LoopMessage::GlobalRemoved(GlobalId::from(id)),
                );
            }
        })
        .register();
    let mut driver = PipewireDriver {
        enumeration: GraphEnumeration::started(core.sync(0)),
        spectrum_taps: SpectrumTaps::new(core.clone(), events.clone()),
        core,
        registry,
        proxies: Proxies::default(),
        events,
        loop_messages,
    };
    connected
        .send(Ok(()))
        .inspect_err(|_| tracing::debug!("pipewire: nobody awaits the connection"))
        .ok();
    while received_messages
        .try_iter()
        .map(|message| driver.update(message))
        .all(|flow| flow == LoopFlow::Continue)
    {
        main_loop.loop_().iterate(Timeout::Infinite);
    }
}
