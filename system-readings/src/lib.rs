pub mod ai_usage_spend;
pub mod apptainer_containers;
pub mod backing_service_availability;
pub mod battery_power_profiles;
pub mod blocking_background_work;
pub mod caldav_tasks_events;
pub mod cgroup_memory_limits;
pub mod ci_runner_tasks;
pub mod container_family_snapshots;
pub mod container_run_state;
pub mod container_runtime_facts;
pub mod cpu_memory_compute;
pub mod delivery_cadence_drivers;
pub mod desktop_notifications;
pub mod desktop_windows_apps;
pub mod disk_storage;
pub mod docker_container_engine;
pub mod flatpak_sandboxes;
pub mod gamepad_controller_input;
pub mod guest_machine_sizing;
pub mod home_assistant_entities;
pub mod host_machine_identity;
pub mod incus_instances;
pub mod login_session_presence;
pub mod lxc_containers;
pub mod media_playback_audio;
pub mod microvm_guests;
pub mod network_connectivity;
pub mod non_empty_text;
pub mod nspawn_containers;
pub mod podman_container_engine;
pub mod portable_media_devices;
pub mod qemu_virtual_machines;
pub mod restarting_counters;
pub mod screen_brightness_color;
pub mod secret_file_reads;
pub mod sqlite_state_store;
pub mod steam_client_files;
pub mod system_protocol_clients;
pub mod systemd_units_journal;
pub mod theme_icons;
pub mod virtualbox_machines;
pub mod vmware_machines;
pub mod voice_dictation_input;
pub mod wallpaper_place_article;
pub mod waydroid_container;
pub mod weather;

use std::{
    convert,
    fmt::{Debug, Display},
    hash::Hash,
};

use futures::Stream;

use crate::delivery_cadence_drivers::DeliveryCadence;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StateChange {
    Changed,
    Unchanged,
}

pub trait SnapshotSource: Clone + Debug + Sized + Send + 'static {
    type Error: Clone + Debug + Display + Send + Into<SourcePresence> + 'static;
    type StreamInputs: Clone + Hash + Send + Sync + 'static;

    const NAME: &'static str;

    fn snapshot_stream(
        inputs: Self::StreamInputs,
    ) -> impl Stream<Item = SnapshotFetch<Self>> + Send;

    fn delivery_cadence(&self) -> DeliveryCadence;
}

pub trait DerivedSource: Sized {
    type Base: SnapshotSource;

    const NAME: &'static str;

    fn derive(base: &Self::Base) -> Self;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourcePresence {
    Present,
    Absent,
}

pub type SnapshotFetch<Source> = Result<Source, <Source as SnapshotSource>::Error>;

impl From<convert::Infallible> for SourcePresence {
    fn from(never: convert::Infallible) -> Self {
        match never {}
    }
}
