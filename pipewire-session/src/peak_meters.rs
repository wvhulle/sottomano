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
        utils::{Direction as Flow, SpaTypes},
    },
    stream::{Stream, StreamFlags, StreamListener, StreamRc, StreamState},
};

use crate::{DeviceFlow, SessionEvents, audio_graph::Change, publish_change};

const PUBLISH_INTERVAL: Duration = Duration::from_millis(66);
const RELEASE: Duration = Duration::from_millis(300);
const STEPS: f32 = 24.0;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Peaks {
    pub output: f32,
    pub input: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct PeakLevel {
    pub(crate) direction: DeviceFlow,
    pub(crate) level: f32,
}

impl Peaks {
    pub(crate) fn apply(&mut self, peak_level: PeakLevel) {
        match peak_level.direction {
            DeviceFlow::Output => self.output = peak_level.level,
            DeviceFlow::Input => self.input = peak_level.level,
        }
    }
}

fn stream_name(direction: DeviceFlow) -> &'static str {
    match direction {
        DeviceFlow::Output => "sottomano-output-meter",
        DeviceFlow::Input => "sottomano-input-meter",
    }
}

fn stream_description(direction: DeviceFlow) -> &'static str {
    match direction {
        DeviceFlow::Output => "Sottomano output level meter",
        DeviceFlow::Input => "Sottomano input level meter",
    }
}

fn remedy(direction: DeviceFlow) -> &'static str {
    match direction {
        DeviceFlow::Output => {
            " — the default sink exposes no monitor ports; check the WirePlumber setting \
             node.features.audio.monitor-ports"
        }
        DeviceFlow::Input => "",
    }
}

#[derive(Debug, thiserror::Error)]
pub enum MeterError {
    #[error("encoding the capture format failed: {0}")]
    Format(GenError),
    #[error("the encoded capture format is not a valid pod")]
    UnreadableFormat,
    #[error("creating the capture stream failed: {0}")]
    Stream(#[from] pipewire::Error),
}

pub(crate) struct Meter {
    _listener: StreamListener<Capture>,
    _stream: StreamRc,
}

pub(crate) fn attach(core: &CoreRc, events: &SessionEvents) -> Vec<Meter> {
    [DeviceFlow::Output, DeviceFlow::Input]
        .into_iter()
        .filter_map(|direction| {
            capture(core, direction, events)
                .inspect_err(|error| {
                    tracing::debug!(stream = stream_name(direction), %error, "audio: no level meter");
                })
                .ok()
        })
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StreamErrorReport {
    Pending,
    Logged,
}

struct Capture {
    direction: DeviceFlow,
    envelope: Envelope,
    published_at: Instant,
    error_report: StreamErrorReport,
    published: f32,
    events: SessionEvents,
}

impl Capture {
    fn new(direction: DeviceFlow, events: SessionEvents, created_at: Instant) -> Self {
        Self {
            direction,
            envelope: Envelope::silent(created_at),
            published_at: created_at,
            error_report: StreamErrorReport::Pending,
            published: 0.0,
            events,
        }
    }

    fn observe(&mut self, peak: f32, now: Instant) {
        self.envelope = self.envelope.decayed_to(now).risen_to(perceptual(peak));
        self.publish(now);
    }

    fn silence(&mut self, now: Instant) {
        self.envelope = Envelope::silent(now);
        self.publish(now);
    }

    #[allow(clippy::float_cmp)]
    fn publish(&mut self, now: Instant) {
        let next = quantize(self.envelope.value);
        let due = now
            .checked_duration_since(self.published_at)
            .expect("the last publish happened at an earlier observation")
            >= PUBLISH_INTERVAL;
        let sustained = next != 0.0 && self.published != 0.0;
        if self.published == next || (sustained && !due) {
            return;
        }
        self.published = next;
        self.published_at = now;
        publish_change(
            &self.events,
            Change::PeakMeasured(PeakLevel {
                direction: self.direction,
                level: next,
            }),
        );
    }

    fn report(&mut self, state: &StreamState) {
        match state {
            StreamState::Error(message) if self.error_report == StreamErrorReport::Pending => {
                self.error_report = StreamErrorReport::Logged;
                tracing::debug!(stream = stream_name(self.direction), %message, remedy = remedy(self.direction), "audio: level meter stopped");
            }
            StreamState::Streaming => self.error_report = StreamErrorReport::Pending,
            _ => {}
        }
    }
}

fn capture(
    core: &CoreRc,
    direction: DeviceFlow,
    events: &SessionEvents,
) -> Result<Meter, MeterError> {
    let mut props = properties! {
        *keys::MEDIA_TYPE => "Audio",
        *keys::MEDIA_CATEGORY => "Capture",
        *keys::NODE_PASSIVE => "true",
        *keys::NODE_NAME => stream_name(direction),
        *keys::NODE_DESCRIPTION => stream_description(direction),
    };
    if direction == DeviceFlow::Output {
        props.insert(*keys::STREAM_CAPTURE_SINK, "true");
    }

    let stream = StreamRc::new(core.clone(), stream_name(direction), props)?;
    let listener = stream
        .add_local_listener_with_user_data(Capture::new(direction, events.clone(), Instant::now()))
        .state_changed(|_, capture, _, state| {
            capture.report(&state);
            if !matches!(state, StreamState::Streaming) {
                capture.silence(Instant::now());
            }
        })
        .process(|stream, capture| {
            if let Some(peak) = quantum_peak(stream) {
                capture.observe(peak, Instant::now());
            }
        })
        .register()?;

    let format = enum_format()?;
    let pod = Pod::from_bytes(&format).ok_or(MeterError::UnreadableFormat)?;
    stream.connect(
        Flow::Input,
        None,
        StreamFlags::AUTOCONNECT | StreamFlags::MAP_BUFFERS,
        &mut [pod],
    )?;
    Ok(Meter {
        _stream: stream,
        _listener: listener,
    })
}

fn quantum_peak(stream: &Stream) -> Option<f32> {
    let mut buffer = stream.dequeue_buffer()?;
    Some(buffer.datas_mut().first_mut().map_or(0.0, sample_peak))
}

fn sample_peak(data: &mut Data) -> f32 {
    let chunk = data.chunk();
    let offset = chunk.offset() as usize;
    let end = offset
        .checked_add(chunk.size() as usize)
        .expect("a chunk offset plus size of two u32 values fits usize");
    data.data()
        .and_then(|samples| samples.get(offset..end.min(samples.len())))
        .map_or(0.0, |region| {
            region
                .as_chunks::<{ size_of::<f32>() }>()
                .0
                .iter()
                .map(|bytes| f32::from_le_bytes(*bytes).abs())
                .fold(0.0, f32::max)
        })
}

fn enum_format() -> Result<Vec<u8>, MeterError> {
    let mut info = AudioInfoRaw::new();
    info.set_format(AudioFormat::F32LE);
    let object = Object {
        type_: SpaTypes::ObjectParamFormat.as_raw(),
        id: ParamType::EnumFormat.as_raw(),
        properties: info.into(),
    };
    PodSerializer::serialize(Cursor::new(Vec::new()), &Value::Object(object))
        .map(|(cursor, _)| cursor.into_inner())
        .map_err(MeterError::Format)
}

#[derive(Debug, Clone, Copy)]
struct Envelope {
    value: f32,
    observed: Instant,
}

impl Envelope {
    fn silent(observed: Instant) -> Self {
        Self {
            value: 0.0,
            observed,
        }
    }

    fn decayed_to(self, now: Instant) -> Self {
        let elapsed = now
            .checked_duration_since(self.observed)
            .expect("the envelope was observed at an earlier sample")
            .as_secs_f32();
        Self {
            value: self.value * (-elapsed / RELEASE.as_secs_f32()).exp(),
            observed: now,
        }
    }

    fn risen_to(self, peak: f32) -> Self {
        Self {
            value: self.value.max(peak),
            ..self
        }
    }
}

fn perceptual(amplitude: f32) -> f32 {
    amplitude.clamp(0.0, 1.0).cbrt()
}

fn quantize(value: f32) -> f32 {
    let steps = (value.clamp(0.0, 1.0) * STEPS).round();
    if steps <= 0.0 { 0.0 } else { steps / STEPS }
}
