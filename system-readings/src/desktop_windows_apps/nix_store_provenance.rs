use std::{
    env::var,
    fs::{canonicalize, read_link},
    io::ErrorKind,
    iter::successors,
    path::{Path, PathBuf},
};

use sottomano_compositor_model::compositor_window_facts::WindowAppId;

const STORE: &str = "/nix/store/";
const HASH_LEN: usize = 32;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PackageVersion {
    Versioned(String),
    Unversioned,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StorePackage {
    pub root: PathBuf,
    pub name: String,
    pub version: PackageVersion,
}

impl StorePackage {
    fn parse(derivation: &str) -> Option<Self> {
        let named = derivation.get(HASH_LEN + 1..).filter(|_| {
            derivation.len() > HASH_LEN
                && derivation.as_bytes()[HASH_LEN] == b'-'
                && derivation[..HASH_LEN]
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric())
        })?;
        let root = Path::new(STORE).join(derivation);
        Some(match version_start(named) {
            Some(start) => Self {
                root,
                name: named[..start].to_owned(),
                version: PackageVersion::Versioned(named[start + 1..].to_owned()),
            },
            None => Self {
                root,
                name: named.to_owned(),
                version: PackageVersion::Unversioned,
            },
        })
    }
}

fn version_start(named: &str) -> Option<usize> {
    named
        .bytes()
        .zip(named.bytes().skip(1))
        .position(|(dash, next)| dash == b'-' && !next.is_ascii_alphabetic())
}

fn derivation(path: &str) -> Option<&str> {
    path.strip_prefix(STORE)?
        .split('/')
        .next()
        .filter(|root| !root.is_empty())
}

#[must_use]
pub fn below_derivation(path: &str) -> Option<&str> {
    path.strip_prefix(STORE)?
        .split_once('/')
        .map(|(_, below)| below)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PackageRuntime {
    WithinPackage,
    Separate(StorePackage),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProfileProvider {
    OutsideProfiles,
    Provided(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LaunchPackaging {
    Unpackaged,
    Packaged {
        package: StorePackage,
        runtime: PackageRuntime,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Provenance {
    pub packaging: LaunchPackaging,
    pub referenced: Vec<StorePackage>,
    pub profile: ProfileProvider,
}

impl Provenance {
    #[must_use]
    pub fn untraced() -> Self {
        Self {
            packaging: LaunchPackaging::Unpackaged,
            referenced: Vec::new(),
            profile: ProfileProvider::OutsideProfiles,
        }
    }

    #[must_use]
    pub fn trace_launch(binary: &Path, arguments: &[String], app_id: &WindowAppId) -> Self {
        let executing = package(binary);
        let candidates = candidates(executing.clone(), arguments);
        let identified = match app_id {
            WindowAppId::Reported(app_id) => {
                let slug = app_slug(app_id);
                candidates
                    .iter()
                    .find(|found| {
                        let lowered_name = found.name.to_lowercase();
                        lowered_name.starts_with(&slug) || slug.starts_with(&lowered_name)
                    })
                    .cloned()
            }
            WindowAppId::Unreported => None,
        };
        let packaging = match identified.or_else(|| executing.clone()) {
            None => LaunchPackaging::Unpackaged,
            Some(package) => LaunchPackaging::Packaged {
                runtime: match executing {
                    Some(exe) if exe.name != package.name => PackageRuntime::Separate(exe),
                    Some(_) | None => PackageRuntime::WithinPackage,
                },
                package,
            },
        };
        let shown_names: Vec<&str> = match &packaging {
            LaunchPackaging::Unpackaged => Vec::new(),
            LaunchPackaging::Packaged {
                package,
                runtime: PackageRuntime::WithinPackage,
            } => vec![package.name.as_str()],
            LaunchPackaging::Packaged {
                package,
                runtime: PackageRuntime::Separate(runtime),
            } => vec![package.name.as_str(), runtime.name.as_str()],
        };
        let referenced = candidates
            .into_iter()
            .filter(|found| !shown_names.contains(&found.name.as_str()))
            .collect();
        Self {
            referenced,
            profile: profile(binary),
            packaging,
        }
    }
}

fn candidates(executing: Option<StorePackage>, arguments: &[String]) -> Vec<StorePackage> {
    let mut found: Vec<StorePackage> = executing.into_iter().collect();
    for candidate in arguments.iter().flat_map(|argument| store_paths(argument)) {
        if !found.iter().any(|seen| seen.name == candidate.name) {
            found.push(candidate);
        }
    }
    found
}

fn app_slug(app_id: &str) -> String {
    app_id.rsplit('.').next().unwrap_or(app_id).to_lowercase()
}

fn package(path: &Path) -> Option<StorePackage> {
    derivation(path.to_str()?).and_then(StorePackage::parse)
}

fn store_paths(argument: &str) -> impl Iterator<Item = StorePackage> + '_ {
    argument
        .match_indices(STORE)
        .filter_map(|(at, _)| derivation(&argument[at..]))
        .filter_map(StorePackage::parse)
}

fn profile(exe: &Path) -> ProfileProvider {
    let Some(installed) = package(exe) else {
        return ProfileProvider::OutsideProfiles;
    };
    let Some(name) = command_name(exe) else {
        return ProfileProvider::OutsideProfiles;
    };
    profile_roots()
        .filter_map(|root| {
            canonicalize(&root)
                .inspect_err(|resolve_failure| {
                    tracing::debug!(
                        "nix provenance: cannot resolve profile {}: {resolve_failure}",
                        root.display()
                    );
                })
                .ok()
        })
        .find_map(|root| provider(&root, &name, &installed))
        .map_or(ProfileProvider::OutsideProfiles, ProfileProvider::Provided)
}

fn profile_roots() -> impl Iterator<Item = PathBuf> {
    let user = var("USER")
        .inspect_err(|user_failure| tracing::debug!("nix provenance: USER: {user_failure}"))
        .ok();
    let home = var("HOME")
        .inspect_err(|home_failure| tracing::debug!("nix provenance: HOME: {home_failure}"))
        .ok();
    [
        user.map(|user| PathBuf::from(format!("/etc/profiles/per-user/{user}"))),
        home.map(|home| PathBuf::from(home).join(".nix-profile")),
        Some(PathBuf::from("/run/current-system/sw")),
    ]
    .into_iter()
    .flatten()
}

fn provider(root: &Path, name: &str, installed: &StorePackage) -> Option<String> {
    let mut chain = vec![package(root)?];
    for hop in hops(root.join("bin").join(name)).filter_map(|hop| package(&hop)) {
        if chain.last() != Some(&hop) {
            chain.push(hop);
        }
    }
    let terminal = chain.last()?;
    let shares_lineage =
        terminal.name.starts_with(&installed.name) || installed.name.starts_with(&terminal.name);
    if !shares_lineage {
        return None;
    }
    chain
        .get(chain.len().checked_sub(2)?)
        .map(|provider| provider.name.clone())
}

fn hops(start: PathBuf) -> impl Iterator<Item = PathBuf> {
    successors(Some(start), |current| {
        let target = match read_link(current) {
            Ok(target) => target,
            Err(link_failure) if link_failure.kind() == ErrorKind::InvalidInput => return None,
            Err(link_failure) => {
                tracing::debug!(
                    "nix provenance: cannot follow {}: {link_failure}",
                    current.display()
                );
                return None;
            }
        };
        if target.is_absolute() {
            return Some(target);
        }
        Some(current.parent()?.join(target))
    })
    .skip(1)
}

fn command_name(exe: &Path) -> Option<String> {
    let file = exe.file_name()?.to_str()?;
    let bare = file.strip_prefix('.').unwrap_or(file);
    Some(bare.strip_suffix("-wrapped").unwrap_or(bare).to_owned())
}
