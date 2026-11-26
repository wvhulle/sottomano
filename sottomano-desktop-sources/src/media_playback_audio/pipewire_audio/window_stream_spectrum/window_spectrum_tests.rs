#![allow(clippy::float_cmp)]

use super::*;
use crate::media_playback_audio::pipewire_audio::audio_graph_state::{AppStream, Levels};

fn app_stream(pid: i32, serial: u64, stream_activity: StreamActivity) -> AppStream {
    AppStream {
        process: StreamProcess::Process(pid),
        serial: StreamSerial::Serial(serial),
        stream_activity,
        levels: Levels::default(),
    }
}

fn muted(mut stream: AppStream) -> AppStream {
    stream.levels.mute_state = MuteState::Muted;
    stream
}

#[test]
fn only_running_unmuted_identified_streams_are_captured() {
    let mut graph = AudioGraph::default();
    graph.add_stream(10, app_stream(100, 1010, StreamActivity::Running));
    graph.add_stream(11, app_stream(100, 1011, StreamActivity::Idle));
    graph.add_stream(12, muted(app_stream(200, 1012, StreamActivity::Running)));
    graph.add_stream(
        13,
        AppStream {
            process: StreamProcess::Unidentified,
            ..app_stream(300, 1013, StreamActivity::Running)
        },
    );
    graph.add_stream(
        14,
        AppStream {
            serial: StreamSerial::Unserialized,
            ..app_stream(400, 1014, StreamActivity::Running)
        },
    );

    assert_eq!(
        audible_streams(&graph),
        HashMap::from([(
            10,
            CapturedStream {
                serial: 1010,
                pid: 100
            }
        )])
    );
}

#[test]
fn streams_of_one_process_merge_into_the_loudest_band_each() {
    let mut first_bands = [0.0; SPECTRUM_BANDS];
    first_bands[0] = 0.75;
    first_bands[1] = 0.25;
    let mut second_bands = [0.0; SPECTRUM_BANDS];
    second_bands[1] = 0.5;
    let stream_spectra = StreamSpectra::from([
        (
            1,
            StreamSpectrum {
                pid: 100,
                spectrum: WindowSpectrum { bands: first_bands },
            },
        ),
        (
            2,
            StreamSpectrum {
                pid: 100,
                spectrum: WindowSpectrum {
                    bands: second_bands,
                },
            },
        ),
        (
            3,
            StreamSpectrum {
                pid: 200,
                spectrum: WindowSpectrum::default(),
            },
        ),
    ]);

    let merged = window_spectra(&stream_spectra);

    assert_eq!(merged.len(), 2);
    assert_eq!(merged[&100].bands[0], 0.75);
    assert_eq!(merged[&100].bands[1], 0.5);
    assert_eq!(merged[&200], WindowSpectrum::default());
}
