mod goertzel_band_levels;
mod tap_stream;

use std::collections::HashMap;

use pipewire::core::CoreRc;

use self::tap_stream::{SpectrumStream, open_spectrum_stream};
use crate::{
    MuteState, SessionEvents,
    audio_graph::{AudioGraph, StreamActivity, StreamFlow},
    object_props::{GlobalId, ObjectSerial, ProcessId},
};

pub const SPECTRUM_BANDS: usize = 12;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct WindowSpectrum {
    pub bands: [f32; SPECTRUM_BANDS],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SpectrumDirection {
    Playback,
    Recording,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct WindowSpectra {
    pub playback: WindowSpectrum,
    pub recording: WindowSpectrum,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct StreamSpectrum {
    pub(crate) process: ProcessId,
    pub(crate) direction: SpectrumDirection,
    pub(crate) spectrum: WindowSpectrum,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct CapturedStream {
    pub(crate) serial: ObjectSerial,
    pub(crate) process: ProcessId,
    pub(crate) direction: SpectrumDirection,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct SpectrumTargets(HashMap<GlobalId, CapturedStream>);

impl AudioGraph {
    pub(crate) fn spectrum_targets(&self) -> SpectrumTargets {
        let graph = self;
        let playback_targets = graph
            .streams
            .iter()
            .filter(|(_, stream)| {
                stream.flow == StreamFlow::Playback
                    && matches!(stream.stream_activity, StreamActivity::Running { .. })
                    && stream.levels.mute_state == MuteState::Audible
            })
            .filter_map(|(id, stream)| {
                Some((
                    *id,
                    CapturedStream {
                        serial: stream.serial,
                        process: graph.stream_process(stream)?,
                        direction: SpectrumDirection::Playback,
                    },
                ))
            });
        let recording_targets = graph
            .microphone_recordings()
            .filter(|recording| recording.stream.levels.mute_state == MuteState::Audible)
            .map(|recording| {
                (
                    recording.stream_node,
                    CapturedStream {
                        serial: recording.source_serial,
                        process: recording.process,
                        direction: SpectrumDirection::Recording,
                    },
                )
            });
        SpectrumTargets(playback_targets.chain(recording_targets).collect())
    }

    #[must_use]
    pub fn process_spectra(&self, process: ProcessId) -> Option<WindowSpectra> {
        self.stream_spectra
            .values()
            .filter(|stream_spectrum| stream_spectrum.process == process)
            .fold(None, |merged: Option<WindowSpectra>, stream_spectrum| {
                let mut window_spectra = merged.unwrap_or_default();
                merged_bands(
                    match stream_spectrum.direction {
                        SpectrumDirection::Playback => &mut window_spectra.playback,
                        SpectrumDirection::Recording => &mut window_spectra.recording,
                    },
                    stream_spectrum.spectrum,
                );
                Some(window_spectra)
            })
    }
}

fn merged_bands(merged: &mut WindowSpectrum, added: WindowSpectrum) {
    merged
        .bands
        .iter_mut()
        .zip(added.bands)
        .for_each(|(merged_band, added_band)| *merged_band = merged_band.max(added_band));
}

enum CaptureAttempt {
    Streaming { _spectrum_stream: SpectrumStream },
    Refused,
}

struct OpenedCapture {
    target: CapturedStream,
    _attempt: CaptureAttempt,
}

pub(crate) struct SpectrumTaps {
    core: CoreRc,
    events: SessionEvents,
    opened_captures: HashMap<GlobalId, OpenedCapture>,
}

impl SpectrumTaps {
    pub(crate) fn new(core: CoreRc, events: SessionEvents) -> Self {
        Self {
            core,
            events,
            opened_captures: HashMap::new(),
        }
    }

    pub(crate) fn reconcile(&mut self, SpectrumTargets(wanted_captures): SpectrumTargets) {
        self.opened_captures.retain(|stream_id, opened_capture| {
            wanted_captures.get(stream_id) == Some(&opened_capture.target)
        });
        let newly_opened: Vec<(GlobalId, OpenedCapture)> = wanted_captures
            .into_iter()
            .filter(|(stream_id, _)| !self.opened_captures.contains_key(stream_id))
            .map(|(stream_id, target)| {
                let attempt =
                    match open_spectrum_stream(&self.core, stream_id, target, &self.events) {
                        Ok(spectrum_stream) => CaptureAttempt::Streaming {
                            _spectrum_stream: spectrum_stream,
                        },
                        Err(open_failure) => {
                            tracing::debug!(
                                stream = %stream_id,
                                process = %target.process,
                                error = %open_failure,
                                "audio: no spectrum capture"
                            );
                            CaptureAttempt::Refused
                        }
                    };
                (
                    stream_id,
                    OpenedCapture {
                        target,
                        _attempt: attempt,
                    },
                )
            })
            .collect();
        self.opened_captures.extend(newly_opened);
    }
}
