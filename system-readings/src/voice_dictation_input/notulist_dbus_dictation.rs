use std::{convert::identity, future::ready};

use futures::{Stream, StreamExt, TryStreamExt, stream};
use notulist_dictation_proxy::{
    BoundShortcuts, Dictation6Proxy, DictationPhase, ShortcutHint, followed_bound_shortcuts,
    followed_dictation_phases, followed_shortcut_hints,
};

use crate::{
    ReadCadence, Source,
    system_protocol_clients::dbus_desktop_buses::{BusReadError, SessionBus},
    voice_dictation_input::notulist_followed_deliveries,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotulistDictation {
    pub phase: DictationPhase,
    pub shortcut_hints: Vec<ShortcutHint>,
    pub bound_shortcuts: BoundShortcuts,
}

enum DictationUpdate {
    Phase(DictationPhase),
    ShortcutHints(Vec<ShortcutHint>),
    BoundShortcuts(BoundShortcuts),
}

impl NotulistDictation {
    fn with_update(mut self, update: DictationUpdate) -> Self {
        match update {
            DictationUpdate::Phase(phase) => self.phase = phase,
            DictationUpdate::ShortcutHints(shortcut_hints) => self.shortcut_hints = shortcut_hints,
            DictationUpdate::BoundShortcuts(bound_shortcuts) => {
                self.bound_shortcuts = bound_shortcuts;
            }
        }
        self
    }
}

async fn followed_dictation(
    proxy: Dictation6Proxy<'static>,
) -> zbus::Result<impl Stream<Item = zbus::Result<NotulistDictation>> + Send> {
    let current = NotulistDictation {
        phase: proxy.phase().await?,
        shortcut_hints: proxy.shortcut_hints().await?,
        bound_shortcuts: proxy.bound_shortcuts().await?,
    };
    let phases = followed_dictation_phases(&proxy)
        .await
        .map_ok(DictationUpdate::Phase);
    let shortcut_hints = followed_shortcut_hints(&proxy)
        .await
        .map_ok(DictationUpdate::ShortcutHints);
    let bound_shortcuts = followed_bound_shortcuts(&proxy)
        .await
        .map_ok(DictationUpdate::BoundShortcuts);
    Ok(
        stream::select(phases, stream::select(shortcut_hints, bound_shortcuts)).scan(
            current,
            |latest, update| {
                ready(Some(update.map(|update| {
                    *latest = latest.clone().with_update(update);
                    latest.clone()
                })))
            },
        ),
    )
}

#[derive(Debug, Clone, Hash)]
pub struct NotulistDictationSource {
    pub session_bus: SessionBus,
}

impl Source for NotulistDictationSource {
    type Value = NotulistDictation;
    type SourceError = BusReadError;

    const NAME: &'static str = "Dictation";

    fn read_values(
        self,
    ) -> impl Stream<Item = Result<NotulistDictation, Self::SourceError>> + Send + 'static {
        let session_bus = self.session_bus;
        notulist_followed_deliveries(session_bus, followed_dictation, identity).fuse()
    }

    fn read_cadence(_value: &Self::Value) -> ReadCadence {
        ReadCadence::Pushed
    }
}
