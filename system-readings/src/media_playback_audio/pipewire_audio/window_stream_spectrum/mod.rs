mod goertzel_band_levels;
mod spectrum_capture_stream;

use std::collections::HashMap;

use pipewire::core::CoreRc;
use tokio::sync::watch;

use self::spectrum_capture_stream::{SpectrumStream, open_spectrum_stream};
use super::{
    MuteState,
    audio_graph_state::{AudioGraph, StreamActivity, StreamProcess, StreamSerial},
};

pub const SPECTRUM_BANDS: usize = 12;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct WindowSpectrum {
    pub bands: [f32; SPECTRUM_BANDS],
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct StreamSpectrum {
    pub(super) pid: i32,
    pub(super) spectrum: WindowSpectrum,
}

pub(super) type StreamSpectra = HashMap<u32, StreamSpectrum>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct CapturedStream {
    pub(super) serial: u64,
    pub(super) pid: i32,
}

pub(super) fn audible_streams(graph: &AudioGraph) -> HashMap<u32, CapturedStream> {
    graph
        .streams
        .iter()
        .filter(|(_, stream)| {
            stream.stream_activity == StreamActivity::Running
                && stream.levels.mute_state == MuteState::Audible
        })
        .filter_map(|(id, stream)| {
            let StreamProcess::Process(pid) = stream.process else {
                return None;
            };
            let StreamSerial::Serial(serial) = stream.serial else {
                return None;
            };
            Some((*id, CapturedStream { serial, pid }))
        })
        .collect()
}

pub(super) fn window_spectra(stream_spectra: &StreamSpectra) -> HashMap<i32, WindowSpectrum> {
    let mut spectra_by_pid: HashMap<i32, WindowSpectrum> = HashMap::new();
    for stream_spectrum in stream_spectra.values() {
        let window_spectrum = spectra_by_pid.entry(stream_spectrum.pid).or_default();
        for (merged_band, stream_band) in window_spectrum
            .bands
            .iter_mut()
            .zip(stream_spectrum.spectrum.bands)
        {
            *merged_band = merged_band.max(stream_band);
        }
    }
    spectra_by_pid
}

enum CaptureAttempt {
    Streaming { _spectrum_stream: SpectrumStream },
    Refused,
}

struct OpenedCapture {
    target: CapturedStream,
    _attempt: CaptureAttempt,
}

pub(super) struct StreamSpectrumCaptures {
    core: CoreRc,
    stream_spectra: watch::Sender<StreamSpectra>,
    opened_captures: HashMap<u32, OpenedCapture>,
}

impl StreamSpectrumCaptures {
    pub(super) fn new(core: CoreRc, stream_spectra: watch::Sender<StreamSpectra>) -> Self {
        Self {
            core,
            stream_spectra,
            opened_captures: HashMap::new(),
        }
    }

    pub(super) fn reconcile(&mut self, wanted_captures: HashMap<u32, CapturedStream>) {
        self.opened_captures.retain(|stream_id, opened_capture| {
            wanted_captures.get(stream_id) == Some(&opened_capture.target)
        });
        for (stream_id, target) in wanted_captures {
            if self.opened_captures.contains_key(&stream_id) {
                continue;
            }
            let attempt =
                match open_spectrum_stream(&self.core, stream_id, target, &self.stream_spectra) {
                    Ok(spectrum_stream) => CaptureAttempt::Streaming {
                        _spectrum_stream: spectrum_stream,
                    },
                    Err(open_failure) => {
                        tracing::debug!(
                            "audio: no spectrum capture for stream {stream_id} of process {}: \
                             {open_failure}",
                            target.pid
                        );
                        CaptureAttempt::Refused
                    }
                };
            self.opened_captures.insert(
                stream_id,
                OpenedCapture {
                    target,
                    _attempt: attempt,
                },
            );
        }
    }
}

#[cfg(test)]
mod window_spectrum_tests;
