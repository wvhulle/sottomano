use std::{
    collections::HashMap,
    fmt::{Display, Formatter, Result as FmtResult},
    future::ready,
    path::PathBuf,
    time::{Duration, SystemTime},
};

use bytesize::ByteSize;
use futures::{Stream, StreamExt, stream};
use serde::Deserialize;
use sottomano_app_integration::finished_commands::{self, successful_stdout};
use tokio::process::Command;

use crate::{
    PolledSource, Source, SourcePresence,
    backing_service_availability::Availability,
    blocking_background_work::{Panicked, PreparedOnce, blocking_poll},
    desktop_windows_apps::{
        installed_app_package::{self, AppProgram},
        nix_flake_pin::{FlakePin, evaluate_version},
        nix_store_packages::{LaunchPackaging, PackageVersion, StorePackage, launch_packaging},
        process_tree_inspection::{LaunchBinary, Watched, launch},
    },
    system_protocol_clients::command_availability::program_availability,
};

mod nixpkgs_meta_entry;

use nixpkgs_meta_entry::nixpkgs_listing;

use crate::{ReadCadence, source_loops::poll_loop};

const NIX_PACKAGE_FACTS_POLLING: Duration = Duration::from_secs(600);

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum InspectedProgram {
    Running(Watched),
    Installed(AppProgram),
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct NixPackageFactsSource {
    pub program: InspectedProgram,
    pub upstream_branch: String,
    pub nixos_flake: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    OutsideStore,
    Command(finished_commands::Error),
    Malformed,
    Interrupted,
}

impl Display for Error {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        match self {
            Error::OutsideStore => formatter.write_str("binary is not in the nix store"),
            Error::Command(error) => error.fmt(formatter),
            Error::Malformed => formatter.write_str("nix returned unreadable output"),
            Error::Interrupted => Panicked.fmt(formatter),
        }
    }
}

impl From<finished_commands::Error> for Error {
    fn from(error: finished_commands::Error) -> Self {
        Error::Command(error)
    }
}

impl From<Panicked> for Error {
    fn from(_: Panicked) -> Self {
        Error::Interrupted
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClosureFacts {
    pub closure_size: ByteSize,
    pub path_count: usize,
    pub own_size: ByteSize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Origin {
    Signed { by: Vec<String> },
    BuiltLocally,
    Unsigned,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Definition {
    pub file: String,
    pub url: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PackageHomepage {
    Listed(String),
    Unlisted,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PackageLicense {
    Spdx(String),
    Unidentified,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NixpkgsEntry {
    pub definition: Definition,
    pub homepage: PackageHomepage,
    pub license: PackageLicense,
    pub generation: Generation,
    pub pin: FlakePin,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NixpkgsListing {
    Listed(NixpkgsEntry),
    Unlisted,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Generation {
    Current,
    Rebuilt { version: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Upstream {
    pub branch: String,
    pub state: UpstreamState,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpstreamState {
    UpToDate,
    Newer { version: String },
    Unevaluated,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NixPackageFacts {
    pub package: StorePackage,
    pub closure: ClosureFacts,
    pub origin: Origin,
    pub registered: SystemTime,
    pub nixpkgs: NixpkgsListing,
    pub upstream: Upstream,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PathInfo {
    closure_size: u64,
    nar_size: u64,
    registration_time: u64,
    #[serde(default)]
    signatures: Vec<String>,
    #[serde(default)]
    ultimate: bool,
}

impl Source for NixPackageFactsSource {
    type Value = NixPackageFacts;
    type SourceError = Error;

    const NAME: &'static str = "Nix";

    fn gate(&self) -> impl Stream<Item = Result<(), Self::SourceError>> + Send + 'static + use<> {
        stream::once(ready(program_availability("nix"))).map(|availability| match availability {
            Availability::Available => Ok(()),
            Availability::Unavailable => {
                Err(Error::Command(finished_commands::Error::NotInstalled {
                    program: "nix".to_owned(),
                }))
            }
        })
    }

    fn read_values(
        self,
    ) -> impl Stream<Item = Result<Self::Value, Self::SourceError>> + Send + 'static {
        poll_loop(self)
    }

    fn read_cadence(_value: &Self::Value) -> ReadCadence {
        ReadCadence::Polled {
            period: Self::POLL_PERIOD,
        }
    }
}

impl PolledSource for NixPackageFactsSource {
    const POLL_PERIOD: Duration = NIX_PACKAGE_FACTS_POLLING;

    type PollState = PreparedOnce<InstalledPackage>;

    async fn poll(
        &self,
        installed_package: &mut PreparedOnce<InstalledPackage>,
    ) -> Result<NixPackageFacts, Self::SourceError> {
        let installed = match installed_package {
            PreparedOnce::Prepared(installed) => installed.clone(),
            PreparedOnce::Unprepared => {
                let installed = InstalledPackage::read(self.clone()).await?;
                *installed_package = PreparedOnce::Prepared(installed.clone());
                installed
            }
        };
        NixPackageFacts::poll_upstream(installed).await
    }
}

#[derive(Debug, Clone)]
pub struct InstalledPackage {
    package: StorePackage,
    root: String,
    upstream_branch: String,
    closure: ClosureFacts,
    origin: Origin,
    registered: SystemTime,
    nixpkgs: NixpkgsListing,
}

impl InstalledPackage {
    async fn read(key: NixPackageFactsSource) -> Result<Self, Error> {
        let program = key.program;
        let package = blocking_poll(move || hovered_package(&program)).await?;
        let root = package
            .root
            .to_str()
            .expect("nix store path names are ascii")
            .to_owned();
        let info = path_info(&root).await?;
        let path_count = successful_stdout(
            "nix",
            Command::new("nix")
                .args(["path-info", "-r", &root])
                .output()
                .await,
        )?
        .lines()
        .count();
        let nixpkgs = nixpkgs_listing(&package, &root, &key.nixos_flake).await;
        Ok(Self {
            closure: ClosureFacts {
                closure_size: ByteSize::b(info.closure_size),
                path_count,
                own_size: ByteSize::b(info.nar_size),
            },
            origin: origin(&info),
            registered: SystemTime::UNIX_EPOCH + Duration::from_secs(info.registration_time),
            nixpkgs,
            package,
            root,
            upstream_branch: key.upstream_branch,
        })
    }
}

impl NixPackageFacts {
    async fn poll_upstream(installed: InstalledPackage) -> Result<Self, Error> {
        let state = upstream_state(
            &installed.package,
            &installed.root,
            &installed.upstream_branch,
        )
        .await;
        Ok(Self {
            package: installed.package,
            closure: installed.closure,
            origin: installed.origin,
            registered: installed.registered,
            nixpkgs: installed.nixpkgs,
            upstream: Upstream {
                branch: installed.upstream_branch,
                state,
            },
        })
    }
}

fn hovered_package(program: &InspectedProgram) -> Result<StorePackage, Error> {
    let packaging = match program {
        InspectedProgram::Running(watched) => {
            let launched = launch(watched.pid).ok_or(Error::OutsideStore)?;
            let LaunchBinary::Resolved(binary) = &launched.binary else {
                return Err(Error::OutsideStore);
            };
            launch_packaging(binary, &launched.arguments, &watched.app_id)
        }
        InspectedProgram::Installed(app_program) => {
            let binary = match app_program.installed_binary() {
                Ok(binary) => binary,
                Err(
                    installed_app_package::Error::NotOnSearchPath
                    | installed_app_package::Error::Unresolved(_)
                    | installed_app_package::Error::Panicked(_),
                ) => return Err(Error::OutsideStore),
            };
            app_program.packaging(&binary)
        }
    };
    match packaging {
        LaunchPackaging::Packaged { package, .. } => Ok(package),
        LaunchPackaging::Unpackaged => Err(Error::OutsideStore),
    }
}

async fn path_info(root: &str) -> Result<PathInfo, Error> {
    let raw = successful_stdout(
        "nix",
        Command::new("nix")
            .args(["path-info", "--json", "--json-format", "1", "-S", root])
            .output()
            .await,
    )?;
    let mut infos: HashMap<String, PathInfo> =
        serde_json::from_str(&raw).map_err(|_| Error::Malformed)?;
    infos.remove(root).ok_or(Error::Malformed)
}

fn origin(info: &PathInfo) -> Origin {
    if info.ultimate {
        Origin::BuiltLocally
    } else if info.signatures.is_empty() {
        Origin::Unsigned
    } else {
        Origin::Signed {
            by: info
                .signatures
                .iter()
                .filter_map(|signature| signature.split_once(':'))
                .map(|(signer, _)| signer.to_owned())
                .collect(),
        }
    }
}

async fn upstream_state(package: &StorePackage, root: &str, branch: &str) -> UpstreamState {
    let installable = format!("github:NixOS/nixpkgs/{branch}#{}", package.name);
    let Some(evaluated) = evaluate_version(&installable).await else {
        return UpstreamState::Unevaluated;
    };
    let same_build = evaluated.store_path == root;
    let same_version = package.version == PackageVersion::Versioned(evaluated.version.clone());
    if same_build || same_version {
        UpstreamState::UpToDate
    } else {
        UpstreamState::Newer {
            version: evaluated.version,
        }
    }
}

impl From<Error> for SourcePresence {
    fn from(failure: Error) -> Self {
        match failure {
            Error::OutsideStore | Error::Command(finished_commands::Error::NotInstalled { .. }) => {
                SourcePresence::Absent
            }
            _ => SourcePresence::Present,
        }
    }
}
