use std::path::Path;

use serde::Deserialize;
use sottomano_app_integration::finished_commands::successful_stdout;
use tokio::process::Command;

use crate::desktop_windows_apps::{
    nix_flake_pin::flake_pin,
    nix_package_facts::{
        Definition, Generation, NixpkgsEntry, NixpkgsListing, PackageHomepage, PackageLicense,
    },
    nix_store_packages::{StorePackage, below_derivation},
};

const NIXPKGS_META: &str = include_str!("nixpkgs_package_meta.nix");

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct NixosVersion {
    nixpkgs_revision: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct EvaluatedMeta {
    store_path: String,
    version: String,
    position: Option<String>,
    homepage: Option<String>,
    license: Option<String>,
}

pub(super) async fn nixpkgs_listing(
    package: &StorePackage,
    root: &str,
    nixos_flake: &Path,
) -> NixpkgsListing {
    nixpkgs_entry(package, root, nixos_flake)
        .await
        .map_or(NixpkgsListing::Unlisted, NixpkgsListing::Listed)
}

async fn nixpkgs_entry(
    package: &StorePackage,
    root: &str,
    nixos_flake: &Path,
) -> Option<NixpkgsEntry> {
    let raw = successful_stdout(
        "nixos-version",
        Command::new("nixos-version")
            .args(["--json"])
            .output()
            .await,
    )
    .inspect_err(|command_failure| {
        tracing::warn!(error = %command_failure, "nix facts: nixos-version");
    })
    .ok()?;
    let system: NixosVersion = serde_json::from_str(&raw)
        .inspect_err(|parse_failure| {
            tracing::warn!(error = %parse_failure, "nix facts: nixos-version output");
        })
        .ok()?;
    let revision = system.nixpkgs_revision;
    let installable = format!("github:NixOS/nixpkgs/{revision}#{}", package.name);
    let raw = successful_stdout(
        "nix",
        Command::new("nix")
            .args([
                "eval",
                "--impure",
                "--json",
                &installable,
                "--apply",
                NIXPKGS_META,
            ])
            .envs([
                ("NIXPKGS_ALLOW_UNFREE", "1"),
                ("NIXPKGS_ALLOW_INSECURE", "1"),
                ("NIXPKGS_ALLOW_BROKEN", "1"),
            ])
            .output()
            .await,
    )
    .inspect_err(|command_failure| {
        tracing::warn!(%installable, error = %command_failure, "nix facts: eval");
    })
    .ok()?;
    let meta: EvaluatedMeta = serde_json::from_str(&raw)
        .inspect_err(|parse_failure| {
            tracing::warn!(%installable, error = %parse_failure, "nix facts: meta");
        })
        .ok()?;
    let pin = flake_pin(&package.name, nixos_flake, &revision, &meta.version).await;
    let generation = if meta.store_path == root {
        Generation::Current
    } else {
        Generation::Rebuilt {
            version: meta.version,
        }
    };
    Some(NixpkgsEntry {
        definition: definition(&meta.position?, &revision)?,
        homepage: meta
            .homepage
            .map_or(PackageHomepage::Unlisted, PackageHomepage::Listed),
        license: meta
            .license
            .map_or(PackageLicense::Unidentified, PackageLicense::Spdx),
        generation,
        pin,
    })
}

fn definition(position: &str, revision: &str) -> Option<Definition> {
    let (file, line) = position.rsplit_once(':')?;
    let relative = below_derivation(file)?;
    Some(Definition {
        file: format!("{relative}:{line}"),
        url: format!("https://github.com/NixOS/nixpkgs/blob/{revision}/{relative}#L{line}"),
    })
}
