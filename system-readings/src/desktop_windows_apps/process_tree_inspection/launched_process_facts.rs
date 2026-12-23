use std::path::PathBuf;

use futures::Stream;
use procfs::process::Process as Proc;
use sottomano_compositor_model::{compositor_ids::WindowId, compositor_window_facts::WindowAppId};
use sottomano_system_ids::ProcessId;
use tokio::task::spawn_blocking;

use crate::{
    ReadCadence, ReadOnceSource, Source,
    blocking_background_work::Panicked,
    desktop_windows_apps::{
        nix_store_packages::{
            LaunchPackaging, ProfileProvider, StorePackage, launch_packaging, profile_provider,
            referenced_packages,
        },
        process_tree_inspection::Error,
    },
    source_loops::read_once_loop,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LaunchBinary {
    Resolved(PathBuf),
    Unreadable,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CgroupScope {
    Unit(String),
    Unreported,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Launch {
    pub binary: LaunchBinary,
    pub arguments: Vec<String>,
    pub scope: CgroupScope,
}

#[must_use]
pub fn launch(pid: ProcessId) -> Option<Launch> {
    let process = Proc::try_from(pid)
        .inspect_err(
            |open_failure| tracing::debug!(%pid, error = %open_failure, "process launch: open"),
        )
        .ok()?;
    Some(Launch {
        binary: match process.exe() {
            Ok(binary) => LaunchBinary::Resolved(binary),
            Err(exe_failure) => {
                tracing::debug!(%pid, error = %exe_failure, "process launch: exe");
                LaunchBinary::Unreadable
            }
        },
        arguments: process.cmdline().unwrap_or_else(|cmdline_failure| {
            tracing::debug!(%pid, error = %cmdline_failure, "process launch: cmdline");
            Vec::new()
        }),
        scope: scope(&process),
    })
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Watched {
    pub window: WindowId,
    pub pid: ProcessId,
    pub app_id: WindowAppId,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Inspection {
    pub pid: ProcessId,
    pub launch: Launch,
    pub packaging: LaunchPackaging,
    pub referenced: Vec<StorePackage>,
    pub profile: ProfileProvider,
}

fn inspect(watched: &Watched) -> Option<Inspection> {
    let launch = launch(watched.pid)?;
    let LaunchBinary::Resolved(binary) = &launch.binary else {
        return Some(Inspection {
            pid: watched.pid,
            launch,
            packaging: LaunchPackaging::Unpackaged,
            referenced: Vec::new(),
            profile: ProfileProvider::OutsideProfiles,
        });
    };
    let packaging = launch_packaging(binary, &launch.arguments, &watched.app_id);
    let referenced = referenced_packages(&packaging, binary, &launch.arguments);
    let profile = profile_provider(binary);
    Some(Inspection {
        pid: watched.pid,
        launch,
        packaging,
        referenced,
        profile,
    })
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct InspectionSource {
    pub watched: Watched,
}

impl Source for InspectionSource {
    type Value = Inspection;
    type SourceError = Error;

    const NAME: &'static str = "Package";

    fn read_values(
        self,
    ) -> impl Stream<Item = Result<Self::Value, Self::SourceError>> + Send + 'static {
        read_once_loop(self)
    }

    fn read_cadence(_value: &Self::Value) -> ReadCadence {
        ReadCadence::ReadOnce
    }
}

impl ReadOnceSource for InspectionSource {
    async fn read_once(&self) -> Result<Inspection, Self::SourceError> {
        let watched = self.watched.clone();
        (Inspection::read(watched)).await
    }
}

impl Inspection {
    async fn read(watched: Watched) -> Result<Self, Error> {
        let pid = watched.pid;
        spawn_blocking(move || inspect(&watched))
            .await
            .map_err(|_| Error::Panicked(Panicked))?
            .ok_or(Error::Exited { pid })
    }
}

fn scope(process: &Proc) -> CgroupScope {
    cgroup_unit(process).map_or(CgroupScope::Unreported, CgroupScope::Unit)
}

fn cgroup_unit(process: &Proc) -> Option<String> {
    let groups = process
        .cgroups()
        .inspect_err(|cgroup_failure| {
            tracing::debug!(pid = %process.pid, error = %cgroup_failure, "process launch: cgroups");
        })
        .ok()?;
    let unified = groups.0.iter().find(|group| group.hierarchy == 0)?;
    let unit = unified.pathname.rsplit('/').find(|part| !part.is_empty())?;
    Some(unit.to_owned())
}
