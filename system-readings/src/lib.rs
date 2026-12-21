pub mod ai_usage_spend;
pub mod apptainer_containers;
pub mod backing_service_availability;
pub mod battery_power_profiles;
pub mod blocking_background_work;
pub mod caldav_tasks_events;
pub mod cgroup_memory_limits;
pub mod ci_runner_tasks;
pub mod clamav_protection;
pub mod container_family_snapshots;
pub mod container_run_state;
pub mod container_runtime_facts;
pub mod cpu_memory_compute;
pub mod desktop_notifications;
pub mod desktop_windows_apps;
pub mod disk_storage;
pub mod docker_container_engine;
pub mod flatpak_sandboxes;
pub mod gamepad_steer_properties;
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
pub mod source_loops;
pub mod sqlite_state_store;
pub mod steam_client_files;
pub mod system_protocol_clients;
pub mod systemd_units_journal;
pub mod theme_icons;
pub mod v4l2_camera_holders;
pub mod virtualbox_machines;
pub mod vmware_machines;
pub mod voice_dictation_input;
pub mod wallpaper_place_article;
pub mod waydroid_container;
pub mod weather;

use std::{
    convert,
    fmt::{Debug, Display},
    future::{Future, ready},
    hash::Hash,
    time::Duration,
};

use futures::{Stream, stream, stream::FusedStream};
use sottomano_toml_config::{Config, secrets::StoredSecret};

use crate::source_loops::{FailureReread, SamplingNeed};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StateChange {
    Changed,
    Unchanged,
}

pub trait Source: Clone + Debug + Sized + Send + Sync + 'static {
    type SourceError: Clone + Debug + Display + Send + Into<SourcePresence> + 'static;
    type SourceInputs: Clone + Hash + Send + Sync + 'static;

    const NAME: &'static str;

    fn gate(
        _inputs: &Self::SourceInputs,
    ) -> impl Stream<Item = Result<(), Self::SourceError>> + Send + 'static + use<Self> {
        stream::once(ready(Ok(())))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PollAlignment {
    FromStart,
    WallClock,
}

pub trait PolledSource: Source {
    const POLL_PERIOD: Duration;
    const POLL_ALIGNMENT: PollAlignment = PollAlignment::FromStart;

    type PollState: Default + Send + 'static;

    fn poll(
        inputs: &Self::SourceInputs,
        state: &mut Self::PollState,
    ) -> impl Future<Output = Result<Self, Self::SourceError>> + Send;
}

pub trait PushedSource: Source {
    fn pushed_values(
        inputs: Self::SourceInputs,
    ) -> impl FusedStream<Item = Result<Self, Self::SourceError>> + Send + 'static;
}

pub trait PushPolledSource: Source {
    type PollState: Default + Send + 'static;

    fn change_triggers(
        inputs: &Self::SourceInputs,
    ) -> impl FusedStream<Item = Result<(), Self::SourceError>> + Send + 'static + use<Self>;

    fn poll(
        inputs: &Self::SourceInputs,
        state: &mut Self::PollState,
    ) -> impl Future<Output = Result<Self, Self::SourceError>> + Send;

    fn poll_period(&self) -> Duration;

    fn sampling_need(&self) -> SamplingNeed {
        SamplingNeed::KeepSampling
    }

    fn failure_reread(_inputs: &Self::SourceInputs) -> FailureReread {
        FailureReread::OnTrigger
    }
}

pub trait ReadOnceSource: Source {
    fn read_once(
        inputs: &Self::SourceInputs,
    ) -> impl Future<Output = Result<Self, Self::SourceError>> + Send;
}

pub trait ShellSource {}

impl ShellSource for Config {}

impl ShellSource for StoredSecret {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourcePresence {
    Present,
    Absent,
}

impl From<convert::Infallible> for SourcePresence {
    fn from(never: convert::Infallible) -> Self {
        match never {}
    }
}
