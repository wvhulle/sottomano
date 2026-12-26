use std::{
    fs::canonicalize,
    io,
    path::{Path, PathBuf},
};

use futures::Stream;
use sottomano_compositor_model::{
    compositor_window_facts::WindowAppId,
    program_launches::{CommandPresence, command_presence},
};
use tokio::task::spawn_blocking;

use crate::{
    ReadCadence, ReadOnceSource, Source, SourcePresence,
    blocking_background_work::Panicked,
    desktop_windows_apps::nix_store_packages::{
        LaunchPackaging, ProfileProvider, StorePackage, launch_packaging, profile_provider,
        referenced_packages,
    },
    source_loops::read_once_loop,
};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct AppProgram {
    pub app_id: String,
    pub program: PathBuf,
    pub arguments: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    #[error("{0}")]
    Panicked(Panicked),
    #[error("the program is not on the search path")]
    NotOnSearchPath,
    #[error("the program path does not resolve: {0}")]
    Unresolved(io::ErrorKind),
}

impl From<Error> for SourcePresence {
    fn from(failure: Error) -> Self {
        match failure {
            Error::NotOnSearchPath => SourcePresence::Absent,
            Error::Panicked(_) | Error::Unresolved(_) => SourcePresence::Present,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstalledAppPackage {
    pub binary: PathBuf,
    pub packaging: LaunchPackaging,
    pub referenced: Vec<StorePackage>,
    pub profile: ProfileProvider,
}

impl AppProgram {
    pub fn installed_binary(&self) -> Result<PathBuf, Error> {
        let CommandPresence::Installed(found) = command_presence(&self.program) else {
            return Err(Error::NotOnSearchPath);
        };
        canonicalize(found).map_err(|resolve_failure| Error::Unresolved(resolve_failure.kind()))
    }

    #[must_use]
    pub fn packaging(&self, binary: &Path) -> LaunchPackaging {
        launch_packaging(
            binary,
            &self.arguments,
            &WindowAppId::Reported(self.app_id.clone()),
        )
    }

    fn installed_package(&self) -> Result<InstalledAppPackage, Error> {
        let binary = self.installed_binary()?;
        let packaging = self.packaging(&binary);
        Ok(InstalledAppPackage {
            referenced: referenced_packages(&packaging, &binary, &self.arguments),
            profile: profile_provider(&binary),
            packaging,
            binary,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct InstalledAppPackageSource {
    pub app_program: AppProgram,
}

impl Source for InstalledAppPackageSource {
    type Value = InstalledAppPackage;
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

impl ReadOnceSource for InstalledAppPackageSource {
    async fn read_once(&self) -> Result<InstalledAppPackage, Self::SourceError> {
        let app_program = self.app_program.clone();
        spawn_blocking(move || app_program.installed_package())
            .await
            .map_err(|_| Error::Panicked(Panicked))?
    }
}
