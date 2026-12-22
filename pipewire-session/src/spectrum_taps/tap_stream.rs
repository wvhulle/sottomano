use std::{
    io::Cursor,
    mem::size_of,
    time::{Duration, Instant},
};

use pipewire::{
    core::CoreRc,
    keys,
    properties::properties,
    spa::{
        buffer::Data,
        param::{
            ParamType,
            audio::{AudioFormat, AudioInfoRaw},
        },
        pod::{
            Object, Pod, Value,
            serialize::{GenError, PodSerializer},
        },
        sys::{SPA_AUDIO_CHANNEL_MONO, SPA_AUDIO_MAX_CHANNELS},
        utils::{Direction as Flow, SpaTypes},
    },
    stream::{Stream, StreamFlags, StreamListener, StreamRc, StreamState},
};

use super::{
    CapturedStream, GlobalId, StreamSpectrum, WindowSpectrum,
    goertzel_band_levels::{RecentSamples, SAMPLE_RATE},
};
use crate::{SessionEvents, audio_graph::Change, publish_change};

const PUBLISH_INTERVAL: Duration = Duration::from_millis(66);
const STREAM_NAME: &str = "sottomano-window-spectrum";

#[derive(Debug, thiserror::Error)]
pub(crate) enum SpectrumStreamError {
    #[error("encoding the capture format failed: {0}")]
    Format(GenError),
    #[error("the encoded capture format is not a valid pod")]
    UnreadableFormat,
    #[error("creating the capture stream failed: {0}")]
    Stream(#[from] pipewire::Error),
}

pub(crate) struct SpectrumStream {
    _listener: StreamListener<SpectrumAnalysis>,
    _stream: StreamRc,
}

struct SpectrumAnalysis {
    stream_id: GlobalId,
    target: CapturedStream,
    recent_samples: RecentSamples,
    published_at: Instant,
    published: WindowSpectrum,
    events: SessionEvents,
}

impl SpectrumAnalysis {
    fn observe(&mut self, data: &mut Data, now: Instant) {
        self.recent_samples.extend(chunk_samples(data));
        let due = now
            .checked_duration_since(self.published_at)
            .expect("the last publish happened at an earlier observation")
            >= PUBLISH_INTERVAL;
        if due {
            self.published_at = now;
            self.publish(self.recent_samples.spectrum());
        }
    }

    fn silence(&mut self) {
        self.recent_samples = RecentSamples::silent();
        self.publish(WindowSpectrum::default());
    }

    fn publish(&mut self, spectrum: WindowSpectrum) {
        if spectrum == self.published {
            return;
        }
        self.published = spectrum;
        publish_change(
            &self.events,
            Change::SpectrumMeasured {
                stream: self.stream_id,
                spectrum: StreamSpectrum {
                    process: self.target.process,
                    direction: self.target.direction,
                    spectrum,
                },
            },
        );
    }
}

impl Drop for SpectrumAnalysis {
    fn drop(&mut self) {
        publish_change(
            &self.events,
            Change::SpectrumClosed {
                stream: self.stream_id,
            },
        );
    }
}

pub(crate) fn open_spectrum_stream(
    core: &CoreRc,
    stream_id: GlobalId,
    target: CapturedStream,
    events: &SessionEvents,
) -> Result<SpectrumStream, SpectrumStreamError> {
    let mut props = properties! {
        *keys::MEDIA_TYPE => "Audio",
        *keys::MEDIA_CATEGORY => "Capture",
        *keys::NODE_PASSIVE => "true",
        *keys::NODE_DONT_RECONNECT => "true",
        "node.dont-fallback" => "true",
        "node.dont-move" => "true",
        *keys::NODE_NAME => STREAM_NAME,
    };
    props.insert(
        *keys::NODE_DESCRIPTION,
        format!("Sottomano spectrum of process {}", target.process),
    );
    props.insert("target.object", target.serial.to_string());

    let stream = StreamRc::new(core.clone(), STREAM_NAME, props)?;
    let analysis = SpectrumAnalysis {
        stream_id,
        target,
        recent_samples: RecentSamples::silent(),
        published_at: Instant::now(),
        published: WindowSpectrum::default(),
        events: events.clone(),
    };
    let listener = stream
        .add_local_listener_with_user_data(analysis)
        .state_changed(|_, analysis, _, state| {
            if let StreamState::Error(message) = &state {
                tracing::debug!(
                    process = %analysis.target.process,
                    error = %message,
                    "audio: spectrum capture stopped"
                );
            }
            if !matches!(state, StreamState::Streaming) {
                analysis.silence();
            }
        })
        .process(observe_quantum)
        .register()?;

    let format = mono_format()?;
    let pod = Pod::from_bytes(&format).ok_or(SpectrumStreamError::UnreadableFormat)?;
    stream.connect(
        Flow::Input,
        None,
        StreamFlags::AUTOCONNECT | StreamFlags::MAP_BUFFERS,
        &mut [pod],
    )?;
    Ok(SpectrumStream {
        _stream: stream,
        _listener: listener,
    })
}

fn observe_quantum(stream: &Stream, analysis: &mut SpectrumAnalysis) {
    let Some(mut buffer) = stream.dequeue_buffer() else {
        return;
    };
    if let Some(data) = buffer.datas_mut().first_mut() {
        analysis.observe(data, Instant::now());
    }
}

fn chunk_samples(data: &mut Data) -> Vec<f32> {
    let chunk = data.chunk();
    let offset = chunk.offset() as usize;
    let end = offset
        .checked_add(chunk.size() as usize)
        .expect("a chunk offset plus size of two u32 values fits usize");
    data.data()
        .and_then(|samples| samples.get(offset..end.min(samples.len())))
        .map_or_else(Vec::new, |region| {
            region
                .as_chunks::<{ size_of::<f32>() }>()
                .0
                .iter()
                .map(|bytes| f32::from_le_bytes(*bytes))
                .collect()
        })
}

fn mono_format() -> Result<Vec<u8>, SpectrumStreamError> {
    let mut info = AudioInfoRaw::new();
    info.set_format(AudioFormat::F32LE);
    info.set_rate(SAMPLE_RATE);
    info.set_channels(1);
    let mut position = [0; SPA_AUDIO_MAX_CHANNELS as usize];
    position[0] = SPA_AUDIO_CHANNEL_MONO;
    info.set_position(position);
    let object = Object {
        type_: SpaTypes::ObjectParamFormat.as_raw(),
        id: ParamType::EnumFormat.as_raw(),
        properties: info.into(),
    };
    PodSerializer::serialize(Cursor::new(Vec::new()), &Value::Object(object))
        .map(|(cursor, _)| cursor.into_inner())
        .map_err(SpectrumStreamError::Format)
}
