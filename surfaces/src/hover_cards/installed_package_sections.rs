use sottomano_system_readings::desktop_windows_apps::{
    installed_app_package::InstalledAppPackage,
    nix_flake_pin::FlakePin,
    nix_package_facts::{
        NixPackageFacts, NixpkgsListing, Origin, PackageHomepage, PackageLicense, UpstreamState,
    },
    nix_store_packages::{
        LaunchPackaging, PackageRuntime, PackageVersion, ProfileProvider, StorePackage,
    },
};
use sottomano_toml_config::severity::Severity;

use crate::{
    glyph_icons::simple_icons::SimpleIcon,
    hover_cards::{
        hover_card_body::{SectionBody, dictionary_table},
        value_cells::{LabeledValue, ValueCell},
    },
    localized_text::localized_quantities::Quantity,
};

pub(crate) fn versioned(key: &'static str, package: &StorePackage) -> LabeledValue {
    let named = match &package.version {
        PackageVersion::Versioned(version) => format!("{} {version}", package.name),
        PackageVersion::Unversioned => package.name.clone(),
    };
    LabeledValue::new(key, named)
}

#[must_use]
pub fn installed_package_section(installed: &InstalledAppPackage) -> SectionBody {
    let package_rows = match &installed.packaging {
        LaunchPackaging::Packaged { package, runtime } => {
            let runtime_row = match runtime {
                PackageRuntime::Separate(runtime) => vec![versioned("Runtime", runtime)],
                PackageRuntime::WithinPackage => Vec::new(),
            };
            [LabeledValue::new("Package", package.name.as_str())]
                .into_iter()
                .chain(runtime_row)
                .collect()
        }
        LaunchPackaging::Unpackaged => Vec::new(),
    };
    let referenced_rows = installed
        .referenced
        .iter()
        .map(|referenced| versioned("Referenced", referenced));
    let profile_row = match &installed.profile {
        ProfileProvider::Provided(profile) => vec![LabeledValue::new("Profile", profile.as_str())],
        ProfileProvider::OutsideProfiles => Vec::new(),
    };
    SectionBody::from(dictionary_table(
        package_rows
            .into_iter()
            .chain(referenced_rows)
            .chain(profile_row)
            .chain([LabeledValue::new(
                "Binary",
                ValueCell::Path(installed.binary.clone()),
            )]),
    ))
}

pub(crate) fn homepage_link(url: String) -> ValueCell {
    let label = ["https://", "http://"]
        .into_iter()
        .find_map(|scheme| url.strip_prefix(scheme))
        .unwrap_or(&url)
        .to_owned();
    ValueCell::Link { label, url }
}

fn nixpkgs_rows(nix_package_facts: &NixPackageFacts) -> Vec<LabeledValue> {
    let NixpkgsListing::Listed(entry) = &nix_package_facts.nixpkgs else {
        return Vec::new();
    };
    let homepage_row = match &entry.homepage {
        PackageHomepage::Listed(homepage) => vec![LabeledValue::new(
            "Homepage",
            homepage_link(homepage.clone()),
        )],
        PackageHomepage::Unlisted => Vec::new(),
    };
    let license_row = match &entry.license {
        PackageLicense::Spdx(license) => vec![LabeledValue::new("License", license.as_str())],
        PackageLicense::Unidentified => Vec::new(),
    };
    homepage_row
        .into_iter()
        .chain([LabeledValue::new(
            "Nix file",
            ValueCell::BrandedLink {
                label: entry.definition.file.clone(),
                url: entry.definition.url.clone(),
                glyph: SimpleIcon::NixOS.into(),
            },
        )])
        .chain(license_row)
        .collect()
}

fn available_version_rows(nix_package_facts: &NixPackageFacts) -> Vec<LabeledValue> {
    let installed_version = match &nix_package_facts.package.version {
        PackageVersion::Versioned(version) => vec![version.as_str()],
        PackageVersion::Unversioned => Vec::new(),
    };
    let pinned_version = match &nix_package_facts.nixpkgs {
        NixpkgsListing::Listed(entry) => match &entry.pin {
            FlakePin::Moved { version } if !installed_version.contains(&version.as_str()) => {
                vec![version.as_str()]
            }
            _ => Vec::new(),
        },
        NixpkgsListing::Unlisted => Vec::new(),
    };
    let upstream = &nix_package_facts.upstream;
    let latest_version = match &upstream.state {
        UpstreamState::Newer { version }
            if !installed_version.contains(&version.as_str())
                && !pinned_version.contains(&version.as_str()) =>
        {
            vec![version.as_str()]
        }
        _ => Vec::new(),
    };
    installed_version
        .iter()
        .map(|version| LabeledValue::new("Version", *version))
        .chain(pinned_version.iter().map(|version| {
            LabeledValue::new(
                "Pinned in flake.lock",
                format!("{version}, rebuild to install it"),
            )
            .level(Severity::Warning)
        }))
        .chain(latest_version.iter().map(|version| {
            LabeledValue::new(format!("Latest in {}", upstream.branch), *version)
                .level(Severity::Warning)
        }))
        .collect()
}

#[must_use]
pub fn installed_nix_facts_section(nix_package_facts: &NixPackageFacts) -> SectionBody {
    let closure = &nix_package_facts.closure;
    let origin_row = match &nix_package_facts.origin {
        Origin::Signed { .. } => Vec::new(),
        Origin::BuiltLocally => vec![LabeledValue::new("Obtained", "built locally")],
        Origin::Unsigned => {
            vec![LabeledValue::new("Obtained", "unsigned").level(Severity::Warning)]
        }
    };
    SectionBody::from(dictionary_table(
        nixpkgs_rows(nix_package_facts)
            .into_iter()
            .chain([
                LabeledValue::new(
                    "Closure size",
                    format!(
                        "{} in {} paths",
                        closure.closure_size.display().iec(),
                        closure.path_count
                    ),
                ),
                LabeledValue::new("Own size", Quantity::size(closure.own_size)),
                LabeledValue::new(
                    "Added",
                    ValueCell::RelativeMoment(nix_package_facts.registered.into()),
                ),
            ])
            .chain(origin_row)
            .chain(available_version_rows(nix_package_facts)),
    ))
}
