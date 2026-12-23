use std::collections::BTreeMap;

use sottomano_surfaces::hover_cards::latest_source_value::LatestSourceValue;
use sottomano_system_readings::{
    media_playback_audio::pipewire_audio::{
        AudioGraph, AudioGraphSource, ProcessId, WindowCapture,
    },
    v4l2_camera_holders::{self, CameraHoldersSource},
};

#[derive(Clone, Copy)]
pub struct CaptureReadings<'readings> {
    pub graph: &'readings LatestSourceValue<AudioGraphSource>,
    pub camera_holders: &'readings LatestSourceValue<CameraHoldersSource>,
}

impl CaptureReadings<'_> {
    #[must_use]
    pub fn capturing_processes(&self) -> BTreeMap<ProcessId, WindowCapture> {
        let empty_graph = AudioGraph::default();
        let graph = self.graph.get().unwrap_or(&empty_graph);
        match self.camera_holders.get() {
            Some(camera_holders) => v4l2_camera_holders::capturing_processes(graph, camera_holders),
            None => graph.capturing_processes(),
        }
    }

    #[must_use]
    pub fn process_captures(&self, process: ProcessId) -> WindowCapture {
        let empty_graph = AudioGraph::default();
        let graph = self.graph.get().unwrap_or(&empty_graph);
        match self.camera_holders.get() {
            Some(camera_holders) => {
                v4l2_camera_holders::process_captures(graph, camera_holders, process)
            }
            None => graph.process_captures(process),
        }
    }
}
