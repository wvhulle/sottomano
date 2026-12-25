mod copied_formats;
pub mod copied_text_kind;
pub mod secret_text;
mod watch_connection;
mod watch_events;

use std::sync::Arc;

use futures::{Stream, StreamExt, TryFutureExt, stream};

pub use self::copied_formats::{CopiedSelection, PixelExtent};
use self::{
    secret_text::CopiedSecret,
    watch_connection::{SelectionWatch, WatchStep},
};
use crate::{
    ReadCadence, Source, SourcePresence,
    system_protocol_clients::wayland_protocol_errors::WaylandProtocolError,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WatchedSelection {
    Empty,
    Secret(CopiedSecret),
    Copied(CopiedSelection),
}

#[derive(Debug, Clone, thiserror::Error)]
#[error("{protocol_error}")]
pub struct ClipboardWatchError {
    protocol_error: Arc<WaylandProtocolError>,
}

impl From<WaylandProtocolError> for ClipboardWatchError {
    fn from(protocol_error: WaylandProtocolError) -> Self {
        Self {
            protocol_error: Arc::new(protocol_error),
        }
    }
}

impl From<ClipboardWatchError> for SourcePresence {
    fn from(watch_error: ClipboardWatchError) -> Self {
        match *watch_error.protocol_error {
            WaylandProtocolError::ProtocolUnavailable { .. } => SourcePresence::Absent,
            WaylandProtocolError::Connect(_)
            | WaylandProtocolError::NoSeat
            | WaylandProtocolError::Io(_) => SourcePresence::Present,
        }
    }
}

#[derive(Debug, Clone, Hash)]
pub struct ClipboardSelectionWatchSource;

impl Source for ClipboardSelectionWatchSource {
    type Value = WatchedSelection;
    type SourceError = ClipboardWatchError;

    const NAME: &'static str = "Clipboard selection";

    fn read_values(
        self,
    ) -> impl Stream<Item = Result<WatchedSelection, Self::SourceError>> + Send + 'static {
        watched_selections().try_flatten_stream().fuse()
    }

    fn read_cadence(_value: &Self::Value) -> ReadCadence {
        ReadCadence::Pushed
    }
}

async fn watched_selections() -> Result<
    impl Stream<Item = Result<WatchedSelection, ClipboardWatchError>> + Send,
    ClipboardWatchError,
> {
    let watch = SelectionWatch::connect().await?;
    Ok(stream::try_unfold(watch, async |mut watch| {
        Ok::<_, ClipboardWatchError>(match watch.next_change().await? {
            WatchStep::Changed(watched) => Some((watched, watch)),
            WatchStep::DeviceFinished => None,
        })
    }))
}
